//! Mine, yours and ours: who owns each account, line and split part.
use fin_app::transactions::SplitPart;
use fin_app::App;
use fin_core::NaiveDate;
use fin_db::owners::Owner;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

const CSV: &str = "Date,Description,Amount\n10/01/2026,ACME PAYROLL,5000.00\n10/06/2026,COSTCO,-300.00\n10/07/2026,BOOKSHOP,-20.00\n";

/// Two people, one joint checking account with three lines.
fn couple() -> (App, String, String) {
    let mut app = App::in_memory().unwrap().with_clock(|| d(2026, 11, 16));
    app.import_statement(CSV.as_bytes(), "Checking", "checking")
        .unwrap();
    let mut h = app.household().unwrap();
    h.people[0].name = "Ana".into();
    let mut ben = h.people[0].clone();
    ben.id = String::new();
    ben.name = "Ben".into();
    h.people.push(ben);
    app.save_household(&h).unwrap();
    let h = app.household().unwrap();
    (app, h.people[0].id.clone(), h.people[1].id.clone())
}

fn txn_id(app: &App, payee: &str) -> i64 {
    app.transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .into_iter()
        .find(|t| t.payee == payee)
        .unwrap()
        .id
}

#[test]
fn people_get_stable_ids_that_survive_a_rename() {
    let (app, ana, ben) = couple();
    assert_ne!(ana, ben);
    assert_eq!(ana.len(), 12);
    let mut h = app.household().unwrap();
    h.people[1].name = "Benjamin".into();
    app.save_household(&h).unwrap();
    assert_eq!(app.household().unwrap().people[1].id, ben);
    let choices = app.owner_choices().unwrap();
    let labels: Vec<_> = choices.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["Ana", "Benjamin", "Joint"]);
    assert_eq!(choices[2].id, "joint");
}

#[test]
fn a_household_saved_before_ids_gets_them_once() {
    let app = App::in_memory().unwrap().with_clock(|| d(2026, 11, 16));
    let mut h = app.household().unwrap();
    h.people[0].id = String::new();
    app.db()
        .set_setting("household", &serde_json::to_string(&h).unwrap())
        .unwrap();
    let first = app.household().unwrap().people[0].id.clone();
    assert_eq!(first.len(), 12);
    assert_eq!(app.household().unwrap().people[0].id, first);
}

#[test]
fn accounts_lines_and_parts_resolve_their_owner() {
    let (mut app, ana, ben) = couple();
    let acct = app.accounts().unwrap()[0].id;
    assert_eq!(app.accounts().unwrap()[0].owner, "joint");
    app.set_account_owner(acct, &ana).unwrap();
    assert_eq!(app.accounts().unwrap()[0].owner, ana);

    let book = txn_id(&app, "BOOKSHOP");
    app.set_txn_owner(book, Some(&ben)).unwrap();
    let costco = txn_id(&app, "COSTCO");
    let part = |c: &str, n| SplitPart {
        category: c.into(),
        cents: n,
        side: None,
    };
    app.set_splits(
        costco,
        vec![part("Groceries", -20_000), part("Clothing", -10_000)],
    )
    .unwrap();
    app.set_split_owners(costco, &[Some("joint".into()), None])
        .unwrap();

    let o = app.owners().unwrap();
    let pay = txn_id(&app, "ACME PAYROLL");
    assert_eq!(o.line(pay, acct), Owner::Person(ana.clone()));
    assert_eq!(o.line(book, acct), Owner::Person(ben.clone()));
    assert_eq!(o.part(costco, acct, 0), Owner::Joint);
    assert_eq!(o.part(costco, acct, 1), Owner::Person(ana.clone()));

    // Back to following the account.
    app.set_txn_owner(book, None).unwrap();
    assert_eq!(app.owners().unwrap().line(book, acct), Owner::Person(ana));
}

#[test]
fn only_people_in_the_household_can_own_things() {
    let (app, _, ben) = couple();
    let acct = app.accounts().unwrap()[0].id;
    assert!(app.set_account_owner(acct, "nobody").is_err());
    assert!(app.set_account_owner(acct, "a b").is_err());
    assert!(app.set_account_owner(999, "joint").is_err());
    app.set_account_owner(acct, &ben).unwrap();
    // Someone removed from the household no longer owns anything: their money reads as joint.
    let mut h = app.household().unwrap();
    h.people.truncate(1);
    app.save_household(&h).unwrap();
    assert_eq!(app.accounts().unwrap()[0].owner, "joint");
}

#[test]
fn owners_survive_a_backup_and_restore() {
    let (mut app, ana, ben) = couple();
    let acct = app.accounts().unwrap()[0].id;
    app.set_account_owner(acct, &ana).unwrap();
    app.set_txn_owner(txn_id(&app, "BOOKSHOP"), Some(&ben))
        .unwrap();
    let costco = txn_id(&app, "COSTCO");
    let part = |c: &str, n| SplitPart {
        category: c.into(),
        cents: n,
        side: None,
    };
    app.set_splits(
        costco,
        vec![part("Groceries", -20_000), part("Clothing", -10_000)],
    )
    .unwrap();
    app.set_split_owners(costco, &[None, Some(ben.clone())])
        .unwrap();
    let backup = app.backup_json().unwrap();

    let mut fresh = App::in_memory().unwrap().with_clock(|| d(2026, 11, 16));
    fresh.restore_backup(&backup).unwrap();
    assert_eq!(fresh.household().unwrap().people[1].id, ben);
    let acct2 = fresh.accounts().unwrap()[0].id;
    assert_eq!(fresh.accounts().unwrap()[0].owner, ana);
    let o = fresh.owners().unwrap();
    assert_eq!(
        o.line(txn_id(&fresh, "BOOKSHOP"), acct2),
        Owner::Person(ben.clone())
    );
    let c2 = txn_id(&fresh, "COSTCO");
    assert_eq!(o.part(c2, acct2, 0), Owner::Person(ana));
    assert_eq!(o.part(c2, acct2, 1), Owner::Person(ben));
}

#[test]
fn owners_are_read_only_after_the_trial() {
    let (app, ana, _) = couple();
    app.db().set_setting("first_run", "2026-01-01").unwrap();
    let acct = app.accounts().unwrap()[0].id;
    assert!(app.set_account_owner(acct, &ana).is_err());
}

#[test]
fn the_transaction_list_shows_each_lines_owner() {
    let (app, ana, ben) = couple();
    let acct = app.accounts().unwrap()[0].id;
    app.set_account_owner(acct, &ana).unwrap();
    app.set_txn_owner(txn_id(&app, "BOOKSHOP"), Some(&ben))
        .unwrap();
    let rows = app.transactions("2026-01-01", "2026-12-31", false).unwrap();
    let book = rows.iter().find(|t| t.payee == "BOOKSHOP").unwrap();
    assert_eq!(
        (book.owner.as_str(), book.owner_by_hand),
        (ben.as_str(), true)
    );
    let pay = rows.iter().find(|t| t.payee == "ACME PAYROLL").unwrap();
    assert_eq!(
        (pay.owner.as_str(), pay.owner_by_hand),
        (ana.as_str(), false)
    );
}

/// A database that already has its own household: the same names, new ids, another order.
fn other_household(names: &[&str]) -> App {
    let app = App::in_memory().unwrap().with_clock(|| d(2026, 11, 16));
    let mut h = app.household().unwrap();
    let p = h.people[0].clone();
    h.people = names
        .iter()
        .map(|n| fin_app::household::PersonRow {
            id: String::new(),
            name: n.to_string(),
            ..p.clone()
        })
        .collect();
    app.save_household(&h).unwrap();
    app
}

fn id_of(app: &App, name: &str) -> String {
    app.household()
        .unwrap()
        .people
        .into_iter()
        .find(|p| p.name == name)
        .unwrap()
        .id
}

fn owned_backup() -> String {
    let (app, ana, ben) = couple();
    let acct = app.accounts().unwrap()[0].id;
    app.set_account_owner(acct, &ana).unwrap();
    app.set_txn_owner(txn_id(&app, "BOOKSHOP"), Some(&ben))
        .unwrap();
    app.backup_json().unwrap()
}

#[test]
fn restored_owners_follow_people_by_name_into_an_existing_household() {
    let mut dst = other_household(&["Ben", "Ana"]);
    let r = dst.restore_backup(&owned_backup()).unwrap();
    assert!(r.unmatched_people.is_empty(), "{:?}", r.unmatched_people);
    let acct = dst.accounts().unwrap()[0].id;
    assert_eq!(dst.accounts().unwrap()[0].owner, id_of(&dst, "Ana"));
    assert_eq!(
        dst.owners().unwrap().line(txn_id(&dst, "BOOKSHOP"), acct),
        Owner::Person(id_of(&dst, "Ben"))
    );
}

#[test]
fn restored_owners_follow_people_by_place_when_names_differ_but_counts_match() {
    let mut dst = other_household(&["Anna", "Benjamin"]);
    let r = dst.restore_backup(&owned_backup()).unwrap();
    assert!(r.unmatched_people.is_empty());
    assert_eq!(dst.accounts().unwrap()[0].owner, id_of(&dst, "Anna"));
}

#[test]
fn owners_with_no_one_to_match_are_reported() {
    let mut dst = other_household(&["Zed"]);
    let r = dst.restore_backup(&owned_backup()).unwrap();
    assert_eq!(r.unmatched_people, ["Ana", "Ben"]);
    assert_eq!(dst.accounts().unwrap()[0].owner, "joint");
}

#[test]
fn removing_a_person_does_not_hand_their_things_to_the_next() {
    let (app, ana, ben) = couple();
    let mut h = app.household().unwrap();
    let mut cat = h.people[0].clone();
    cat.id = String::new();
    cat.name = "Cat".into();
    h.people.push(cat);
    app.save_household(&h).unwrap();
    let saved = app.household().unwrap();
    let cat = saved.people[2].id.clone();
    let acct = app.accounts().unwrap()[0].id;
    app.set_account_owner(acct, &ben).unwrap();
    let ids = |app: &App| -> Vec<String> {
        app.household()
            .unwrap()
            .people
            .into_iter()
            .map(|p| p.id)
            .collect()
    };
    // A screen that drops the ids, with Ben removed: nobody can tell who moved up, so
    // nobody gets Ben's id (and with it his account).
    let mut h = saved.clone();
    h.people.remove(1);
    for p in h.people.iter_mut() {
        p.id = String::new();
    }
    app.save_household(&h).unwrap();
    let now = ids(&app);
    assert!(!now.contains(&ben), "Ben's id is not handed on: {now:?}");
    assert_ne!(app.accounts().unwrap()[0].owner, now[1]);
    // The Retirement screen sends each person's id, so the others keep theirs.
    let mut h = saved.clone();
    h.people.remove(1);
    app.save_household(&h).unwrap();
    assert_eq!(ids(&app), [ana, cat.clone()]);
    assert_ne!(app.accounts().unwrap()[0].owner, cat);
}

#[test]
fn owners_in_a_closed_month_cannot_change() {
    let (app, ana, _ben) = couple();
    app.close_month("2026-10").unwrap();
    let id = txn_id(&app, "COSTCO");
    let err = app.set_txn_owner(id, Some(&ana)).unwrap_err();
    assert!(err.contains("closed"), "{err}");
    let err = app
        .set_split_owners(id, &[Some(ana.clone()), None])
        .unwrap_err();
    assert!(err.contains("closed"), "{err}");
    // The account's October lines follow it, so its owner can't change either.
    let acct = app.accounts().unwrap()[0].id;
    let err = app.set_account_owner(acct, &ana).unwrap_err();
    assert!(err.contains("closed"), "{err}");
    app.reopen_month("2026-10").unwrap();
    app.set_account_owner(acct, &ana).unwrap();
    app.set_txn_owner(id, Some("joint")).unwrap();
}
