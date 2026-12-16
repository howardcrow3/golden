//! Two copies of Golden sharing one cloud folder.
use ed25519_dalek::SigningKey;
use fin_app::sync_folder::SyncKeys;
use fin_app::App;
use fin_sync::{Folder, HouseholdKey};
use std::collections::BTreeMap;

const CSV: &[u8] =
    b"Date,Description,Amount\n11/02/2026,SHELL,-12.50\n11/03/2026,GIFT SHOP,-40.00\n";

struct Pair {
    a: App,
    b: App,
    ka: SyncKeys,
    kb: SyncKeys,
    folder: Folder,
    _dir: tempfile::TempDir,
}

fn pair() -> Pair {
    let dir = tempfile::tempdir().unwrap();
    let folder = Folder::new(dir.path().join("Golden Household").join("h1"));
    let a = App::in_memory().unwrap();
    let b = App::in_memory().unwrap();
    a.set_sync_capture(true).unwrap();
    b.set_sync_capture(true).unwrap();
    let key = HouseholdKey::random();
    let sa = SigningKey::from_bytes(&[1; 32]);
    let sb = SigningKey::from_bytes(&[2; 32]);
    let ka = SyncKeys {
        household: "h1".into(),
        key: key.clone(),
        signer: sa.clone(),
        partners: BTreeMap::from([(b.sync_device_id().unwrap(), sb.verifying_key())]),
    };
    let kb = SyncKeys {
        household: "h1".into(),
        key,
        signer: sb,
        partners: BTreeMap::from([(a.sync_device_id().unwrap(), sa.verifying_key())]),
    };
    Pair {
        a,
        b,
        ka,
        kb,
        folder,
        _dir: dir,
    }
}

fn lines(a: &App) -> Vec<(String, i64, Option<String>)> {
    let mut v: Vec<_> = a
        .transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .into_iter()
        .map(|t| (t.payee, t.amount_cents, t.category))
        .collect();
    v.sort();
    v
}

#[test]
fn changes_travel_through_the_folder_both_ways() {
    let mut p = pair();
    p.a.import_statement(CSV, "Joint", "checking").unwrap();
    let r = p.a.sync_with_folder(&p.folder, &p.ka, 1_000).unwrap();
    assert!(r.sent > 0);
    let r = p.b.sync_with_folder(&p.folder, &p.kb, 2_000).unwrap();
    assert_eq!(r.files_read, 1);
    assert_eq!(lines(&p.a), lines(&p.b));

    let id = p.b.transactions("2026-01-01", "2026-12-31", false).unwrap()[0].id;
    let mut b = p.b;
    b.set_category(id, "Fuel", false).unwrap();
    b.sync_with_folder(&p.folder, &p.kb, 3_000).unwrap();
    let r = p.a.sync_with_folder(&p.folder, &p.ka, 4_000).unwrap();
    assert_eq!(r.files_read, 1);
    assert!(r.problems.is_empty());
    assert_eq!(lines(&p.a), lines(&b));
    // Nothing new: nothing written, nothing read.
    let r = p.a.sync_with_folder(&p.folder, &p.ka, 5_000).unwrap();
    assert_eq!((r.sent, r.files_read), (0, 0));
}

#[test]
fn a_tampered_file_is_refused_and_later_files_wait_behind_it() {
    let mut p = pair();
    p.a.import_statement(CSV, "Joint", "checking").unwrap();
    p.a.sync_with_folder(&p.folder, &p.ka, 1_000).unwrap();
    let dev = p.a.sync_device_id().unwrap();
    let path = p
        .folder
        .root()
        .join("devices")
        .join(&dev)
        .join("000001.gch");
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[50] ^= 1;
    std::fs::write(&path, &bytes).unwrap();
    let r = p.b.sync_with_folder(&p.folder, &p.kb, 2_000).unwrap();
    assert_eq!(r.files_read, 0);
    assert_eq!(r.problems.len(), 1);
    assert!(lines(&p.b).is_empty());
}

#[test]
fn files_from_a_device_outside_the_household_are_left_alone() {
    let mut p = pair();
    p.a.import_statement(CSV, "Joint", "checking").unwrap();
    p.a.sync_with_folder(&p.folder, &p.ka, 1_000).unwrap();
    p.kb.partners.clear();
    let r = p.b.sync_with_folder(&p.folder, &p.kb, 2_000).unwrap();
    assert_eq!(r.files_read, 0);
    assert!(r.problems[0].contains("unknown device"));
}

#[test]
fn changes_that_could_not_be_written_are_sent_next_time() {
    let mut p = pair();
    p.a.import_statement(CSV, "Joint", "checking").unwrap();
    // A file (not a folder) where the household folder should be: the write fails.
    std::fs::create_dir_all(p.folder.root().parent().unwrap()).unwrap();
    std::fs::write(p.folder.root(), b"blocked").unwrap();
    assert!(p.a.sync_with_folder(&p.folder, &p.ka, 1_000).is_err());
    std::fs::remove_file(p.folder.root()).unwrap();
    let r = p.a.sync_with_folder(&p.folder, &p.ka, 2_000).unwrap();
    assert!(r.sent > 0);
    p.b.sync_with_folder(&p.folder, &p.kb, 3_000).unwrap();
    assert_eq!(lines(&p.a), lines(&p.b));
}

#[test]
fn turning_sync_on_sends_what_was_already_there() {
    let dir = tempfile::tempdir().unwrap();
    let folder = Folder::new(dir.path().join("h1"));
    let mut a = App::in_memory().unwrap();
    a.import_statement(CSV, "Joint", "checking").unwrap();
    let mut b = App::in_memory().unwrap();
    let key = HouseholdKey::random();
    let (sa, sb) = (
        SigningKey::from_bytes(&[1; 32]),
        SigningKey::from_bytes(&[2; 32]),
    );
    let ka = SyncKeys {
        household: "h1".into(),
        key: key.clone(),
        signer: sa.clone(),
        partners: BTreeMap::from([(b.sync_device_id().unwrap(), sb.verifying_key())]),
    };
    let kb = SyncKeys {
        household: "h1".into(),
        key,
        signer: sb,
        partners: BTreeMap::from([(a.sync_device_id().unwrap(), sa.verifying_key())]),
    };
    assert!(a.sync_turn_on().unwrap() >= 3);
    b.sync_turn_on().unwrap();
    a.sync_with_folder(&folder, &ka, 1_000).unwrap();
    b.sync_with_folder(&folder, &kb, 2_000).unwrap();
    assert_eq!(lines(&a), lines(&b));
    assert_eq!(lines(&b).len(), 2);
    // Turning it on again sends nothing more.
    assert_eq!(a.sync_turn_on().unwrap(), 0);
}

#[test]
fn old_files_are_replaced_by_a_snapshot_once_the_partner_has_read_them() {
    let mut p = pair();
    let mut t = 1_000;
    let mut a = p.a;
    for i in 0..4 {
        let csv = format!(
            "Date,Description,Amount\n11/0{}/2026,SHOP {i},-1{i}.00\n",
            i + 1
        );
        a.import_statement(csv.as_bytes(), "Joint", "checking")
            .unwrap();
        a.sync_with_folder(&p.folder, &p.ka, t).unwrap();
        t += 100;
    }
    let dev = a.sync_device_id().unwrap();
    assert_eq!(p.folder.seqs(&dev).unwrap().len(), 4);
    // B hasn't read anything yet: a snapshot is written but no file is removed.
    a.sync_compact(&p.folder, &p.ka, 2).unwrap();
    assert_eq!(p.folder.seqs(&dev).unwrap().len(), 4);
    p.b.sync_with_folder(&p.folder, &p.kb, t).unwrap();
    // B tells A how far it read (in B's next file), then A can tidy up.
    let id = p.b.transactions("2026-01-01", "2026-12-31", false).unwrap()[0].id;
    let mut b = p.b;
    b.set_note_tags(id, "seen", "").unwrap();
    b.sync_with_folder(&p.folder, &p.kb, t + 100).unwrap();
    a.sync_with_folder(&p.folder, &p.ka, t + 200).unwrap();
    assert_eq!(a.sync_compact(&p.folder, &p.ka, 2).unwrap(), 4);
    assert!(p.folder.seqs(&dev).unwrap().is_empty());
    assert!(p.folder.latest_snapshot(&dev).unwrap().is_some());
    assert_eq!(lines(&a), lines(&b));

    // A third copy that starts now (a reinstall) catches up from the snapshot alone.
    let mut c = App::in_memory().unwrap();
    let kc = SyncKeys {
        household: "h1".into(),
        key: p.ka.key.clone(),
        signer: SigningKey::from_bytes(&[3; 32]),
        partners: BTreeMap::from([
            (dev.clone(), p.ka.signer.verifying_key()),
            (b.sync_device_id().unwrap(), p.kb.signer.verifying_key()),
        ]),
    };
    let r = c.sync_with_folder(&p.folder, &kc, t + 300).unwrap();
    assert!(r.problems.is_empty(), "{:?}", r.problems);
    assert_eq!(lines(&c), lines(&a));
    assert_eq!(lines(&c).len(), 4);
    let notes = |x: &App| {
        x.transactions("2026-01-01", "2026-12-31", false)
            .unwrap()
            .into_iter()
            .filter(|t| t.note == "seen")
            .count()
    };
    assert_eq!(notes(&c), 1);
}
