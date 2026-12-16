//! Pairing two copies of Golden through a shared folder.
use chrono::NaiveDate;
use fin_app::App;

fn day(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

const CSV: &[u8] = b"Date,Description,Amount\n11/02/2026,SHELL,-12.50\n";

#[test]
fn invite_join_confirm_and_sync() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = App::in_memory().unwrap();
    let mut b = App::in_memory().unwrap();
    a.import_statement(CSV, "Joint", "checking").unwrap();
    let inv = a
        .sync_create_household(dir.path(), day("2026-12-16"))
        .unwrap();
    assert_eq!(inv.code.len(), 30);
    assert!(inv.folder.contains("Golden Household"));
    assert!(!a.sync_household_status().unwrap().paired);

    let joined = b
        .sync_join_household(dir.path(), &inv.code.to_lowercase(), day("2026-12-17"))
        .unwrap();
    assert_eq!(joined.phrase.split(' ').count(), 6);
    let pending = a.sync_pending_joins().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(
        pending[0].phrase, joined.phrase,
        "both screens show the same words"
    );
    a.sync_accept_join(&pending[0].device).unwrap();
    assert!(a.sync_pending_joins().unwrap().is_empty());
    let sa = a.sync_household_status().unwrap();
    let sb = b.sync_household_status().unwrap();
    assert!(sa.paired && sb.paired);
    assert_eq!(sa.phrase, sb.phrase);
    // The invite is gone once used.
    assert!(b
        .sync_join_household(dir.path(), &inv.code, day("2026-12-17"))
        .is_err());

    a.sync_now(1_000).unwrap().unwrap();
    let r = b.sync_now(2_000).unwrap().unwrap();
    assert!(r.problems.is_empty(), "{:?}", r.problems);
    let lines = b.transactions("2026-01-01", "2026-12-31", false).unwrap();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].payee, "SHELL");
}

#[test]
fn a_wrong_or_old_code_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let a = App::in_memory().unwrap();
    let mut b = App::in_memory().unwrap();
    let inv = a
        .sync_create_household(dir.path(), day("2026-12-01"))
        .unwrap();
    let err = b
        .sync_join_household(
            dir.path(),
            "00000-00000-00000-00000-000000",
            day("2026-12-02"),
        )
        .unwrap_err();
    assert!(err.contains("doesn't open"));
    assert!(b
        .sync_join_household(dir.path(), "12345", day("2026-12-02"))
        .is_err());
    let err = b
        .sync_join_household(dir.path(), &inv.code, day("2026-12-20"))
        .unwrap_err();
    assert!(err.contains("expired"));
    let empty = tempfile::tempdir().unwrap();
    let err = b
        .sync_join_household(empty.path(), &inv.code, day("2026-12-02"))
        .unwrap_err();
    assert!(err.contains("No invite"));
    // A fresh code works.
    let again = a.sync_new_invite(day("2026-12-20")).unwrap();
    b.sync_join_household(dir.path(), &again.code, day("2026-12-20"))
        .unwrap();
}

#[test]
fn joining_never_starts_a_new_trial() {
    fn fixed() -> NaiveDate {
        day("2026-12-12")
    }
    let dir = tempfile::tempdir().unwrap();
    let a = App::in_memory().unwrap().with_clock(fixed);
    a.license_status(day("2026-12-01")).unwrap();
    let mut b = App::in_memory().unwrap().with_clock(fixed);
    b.license_status(day("2026-12-10")).unwrap();
    let inv = a
        .sync_create_household(dir.path(), day("2026-12-10"))
        .unwrap();
    b.sync_join_household(dir.path(), &inv.code, day("2026-12-10"))
        .unwrap();
    assert_eq!(
        b.db().get_setting("first_run").unwrap().as_deref(),
        Some("2026-12-01")
    );
}

#[test]
fn one_household_per_computer_and_the_secrets_stay_out_of_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let a = App::in_memory().unwrap();
    a.sync_create_household(dir.path(), day("2026-12-01"))
        .unwrap();
    assert!(a
        .sync_create_household(dir.path(), day("2026-12-01"))
        .is_err());
    let key = a.db().get_setting("sync.household").unwrap().unwrap();
    let key: serde_json::Value = serde_json::from_str(&key).unwrap();
    let secret = key["key"].as_str().unwrap().to_string();
    for e in walk(dir.path()) {
        let bytes = std::fs::read(&e).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains(&secret));
    }
}

fn walk(p: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = vec![];
    for e in std::fs::read_dir(p).unwrap().flatten() {
        if e.path().is_dir() {
            out.extend(walk(&e.path()));
        } else {
            out.push(e.path());
        }
    }
    out
}

fn paired() -> (tempfile::TempDir, App, App) {
    let dir = tempfile::tempdir().unwrap();
    let mut a = App::in_memory().unwrap();
    let mut b = App::in_memory().unwrap();
    a.import_statement(CSV, "Joint", "checking").unwrap();
    let today = chrono::Local::now().date_naive();
    let inv = a.sync_create_household(dir.path(), today).unwrap();
    b.sync_join_household(dir.path(), &inv.code, today).unwrap();
    let p = a.sync_pending_joins().unwrap();
    a.sync_accept_join(&p[0].device).unwrap();
    a.sync_now(1_000).unwrap();
    b.sync_now(2_000).unwrap();
    (dir, a, b)
}

#[test]
fn leaving_keeps_both_copies_and_the_partner_can_take_back_the_key() {
    let (dir, mut a, b) = paired();
    let b_dev = b.sync_device_id().unwrap();
    b.sync_leave_household().unwrap();
    assert!(!b.sync_household_status().unwrap().paired);
    assert!(b.sync_household_status().unwrap().folder.is_none());
    assert_eq!(
        b.transactions("2026-01-01", "2026-12-31", false)
            .unwrap()
            .len(),
        1,
        "B keeps its copy"
    );
    assert!(
        !b.connections()
            .unwrap()
            .items
            .iter()
            .find(|i| i.name == "Household sync")
            .unwrap()
            .in_use
    );
    let st = a.sync_household_status().unwrap();
    assert_eq!(st.partners_gone, vec![b_dev.clone()]);
    let old_key = a.db().get_setting("sync.household").unwrap().unwrap();
    a.sync_remove_partner(&b_dev).unwrap();
    let new_key = a.db().get_setting("sync.household").unwrap().unwrap();
    assert_ne!(old_key, new_key);
    assert!(a.sync_household_status().unwrap().partners.is_empty());
    assert_eq!(
        a.transactions("2026-01-01", "2026-12-31", false)
            .unwrap()
            .len(),
        1,
        "A keeps everything"
    );

    // A new partner joins under the new key and catches up from the snapshot alone.
    let mut c = App::in_memory().unwrap();
    let today = chrono::Local::now().date_naive();
    let inv = a.sync_new_invite(today).unwrap();
    c.sync_join_household(dir.path(), &inv.code, today).unwrap();
    let p = a.sync_pending_joins().unwrap();
    a.sync_accept_join(&p[0].device).unwrap();
    let r = c.sync_now(3_000).unwrap().unwrap();
    assert!(r.problems.is_empty(), "{:?}", r.problems);
    assert_eq!(
        c.transactions("2026-01-01", "2026-12-31", false)
            .unwrap()
            .len(),
        1
    );
    a.sync_now(4_000).unwrap();
}

#[test]
fn erasing_this_computer_leaves_the_household_without_touching_the_partner() {
    let (_dir, mut a, mut b) = paired();
    b.erase_all_data("DELETE").unwrap();
    assert!(b.sync_household_status().unwrap().folder.is_none());
    a.sync_now(5_000).unwrap();
    assert_eq!(
        a.transactions("2026-01-01", "2026-12-31", false)
            .unwrap()
            .len(),
        1
    );
}
