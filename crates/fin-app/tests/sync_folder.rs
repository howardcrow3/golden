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
