//! Watched folders (such as Downloads): several of them, each copied or moved into the Golden
//! folder, only statements and bills or everything, and paused when wanted. Everything goes
//! through the Inbox pipeline, so nothing is counted twice.
use fin_app::watch::{WatchMode, WatchedFolder};
use fin_app::App;
use fin_core::NaiveDate;
use fin_ingest::ocr::Ocr;
use std::path::Path;
use std::sync::Arc;

struct FakeOcr;
impl Ocr for FakeOcr {
    fn read_image(&self, bytes: &[u8]) -> Result<String, String> {
        let text = String::from_utf8_lossy(&bytes[3..]).to_string();
        if text.trim().is_empty() {
            Err("nothing to read".into())
        } else {
            Ok(text)
        }
    }
}

fn scan(text: &str) -> Vec<u8> {
    let mut b = vec![0xFF, 0xD8, 0xFF];
    b.extend_from_slice(text.as_bytes());
    b
}

fn app(root: &Path) -> App {
    let mut a = App::in_memory()
        .unwrap()
        .with_clock(|| NaiveDate::from_ymd_opt(2026, 11, 20).unwrap())
        .with_library(Some(root.to_path_buf()));
    a.set_ocr(Some(Arc::new(FakeOcr)));
    a
}

const PSE: &str = "PUGET SOUND ENERGY\nPO Box 91269 Bellevue WA\nAccount Number: 2200 1234 5678\nBill Date: Nov 14, 2026\nElectric service 712 kWh\nAmount Due $142.37\nDue Date 12/05/2026\nPay online at pse.com";
const BILL_PATH: &str =
    "Bills/Puget Sound Energy/2026/2026 November 14 Puget Sound Energy Electric bill 5678.jpg";

fn look(a: &mut App, path: &Path) -> fin_app::watch::WatchScan {
    let w = a
        .watched_folders()
        .unwrap()
        .into_iter()
        .find(|w| Path::new(&w.path) == path)
        .unwrap();
    a.scan_one_watched(&w, 0)
}

#[test]
fn several_folders_can_be_watched_and_each_is_refused_twice() {
    let root = tempfile::tempdir().unwrap();
    let one = tempfile::tempdir().unwrap();
    let two = tempfile::tempdir().unwrap();
    let a = app(root.path());
    a.add_watched_folder(&one.path().to_string_lossy(), WatchMode::Copy, true)
        .unwrap();
    let list = a
        .add_watched_folder(&two.path().to_string_lossy(), WatchMode::Move, false)
        .unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[1].mode, WatchMode::Move);
    assert!(!list[1].only_financial);
    assert!(a
        .add_watched_folder(&one.path().to_string_lossy(), WatchMode::Copy, true)
        .unwrap_err()
        .contains("already"));
    assert!(a
        .add_watched_folder("/not/a/folder", WatchMode::Copy, true)
        .is_err());
    let list = a
        .remove_watched_folder(&one.path().to_string_lossy())
        .unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].path, two.path().to_string_lossy());
}

#[test]
fn the_golden_folder_itself_cannot_be_watched() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("Bills")).unwrap();
    let a = app(root.path());
    assert!(a
        .add_watched_folder(&root.path().to_string_lossy(), WatchMode::Copy, true)
        .is_err());
    assert!(a
        .add_watched_folder(
            &root.path().join("Bills").to_string_lossy(),
            WatchMode::Copy,
            true
        )
        .is_err());
}

#[test]
fn copy_leaves_the_download_and_move_takes_it_once_filed() {
    let root = tempfile::tempdir().unwrap();
    let copy = tempfile::tempdir().unwrap();
    let moved = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    a.add_watched_folder(&copy.path().to_string_lossy(), WatchMode::Copy, true)
        .unwrap();
    a.add_watched_folder(&moved.path().to_string_lossy(), WatchMode::Move, true)
        .unwrap();
    std::fs::write(copy.path().join("bill.jpg"), scan(PSE)).unwrap();
    let s = look(&mut a, copy.path());
    assert_eq!(s.filed.len(), 1);
    assert!(
        copy.path().join("bill.jpg").exists(),
        "copy keeps the original"
    );
    assert!(root.path().join(BILL_PATH).exists());

    // The same bill downloaded again into the move folder: already filed, so nothing new is
    // added, and the extra copy is taken away.
    std::fs::write(moved.path().join("bill (1).jpg"), scan(PSE)).unwrap();
    let s = look(&mut a, moved.path());
    assert_eq!(s.filed.len(), 1);
    assert!(s.filed[0].duplicate);
    assert!(!moved.path().join("bill (1).jpg").exists());
    assert_eq!(a.vault_list("").unwrap().len(), 1, "never filed twice");
}

#[test]
fn only_statements_and_bills_unless_everything_is_asked_for() {
    let root = tempfile::tempdir().unwrap();
    let picky = tempfile::tempdir().unwrap();
    let all = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    a.add_watched_folder(&picky.path().to_string_lossy(), WatchMode::Move, true)
        .unwrap();
    a.add_watched_folder(&all.path().to_string_lossy(), WatchMode::Copy, false)
        .unwrap();
    std::fs::write(picky.path().join("beach.jpg"), scan("a photo of the beach")).unwrap();
    let s = look(&mut a, picky.path());
    assert!(s.filed.is_empty() && s.failed.is_empty());
    assert!(
        picky.path().join("beach.jpg").exists(),
        "not ours, so not moved"
    );
    std::fs::write(
        all.path().join("manual.jpg"),
        scan("Owner's manual for the blender"),
    )
    .unwrap();
    let s = look(&mut a, all.path());
    assert_eq!(s.filed.len(), 1);
    assert_eq!(a.vault_list("").unwrap().len(), 1);
}

#[test]
fn paused_folders_are_skipped_until_resumed() {
    let root = tempfile::tempdir().unwrap();
    let dl = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let list = a
        .add_watched_folder(&dl.path().to_string_lossy(), WatchMode::Copy, true)
        .unwrap();
    let mut w: WatchedFolder = list[0].clone();
    w.paused = true;
    a.update_watched_folder(&w).unwrap();
    std::fs::write(dl.path().join("bill.jpg"), scan(PSE)).unwrap();
    // Old enough to be past the settle time is not needed: a paused folder isn't opened.
    assert!(a.scan_watched_folders().is_empty());
    assert!(a.scan_watched().is_none());
    w.paused = false;
    a.update_watched_folder(&w).unwrap();
    let r = a.scan_watched().unwrap();
    assert_eq!(r.found, 1);
    assert_eq!(a.vault_list("").unwrap().len(), 1);
}

#[test]
fn the_older_single_watched_folder_becomes_the_first_of_the_list() {
    let root = tempfile::tempdir().unwrap();
    let dl = tempfile::tempdir().unwrap();
    let a = app(root.path());
    let w = a
        .watch_folder(&dl.path().to_string_lossy(), "Checking", "checking")
        .unwrap();
    assert_eq!(w.mode, WatchMode::Copy);
    assert!(w.only_financial);
    let list = a.watched_folders().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].account, "Checking");
    // Watching it again only changes the CSV account.
    a.watch_folder(&dl.path().to_string_lossy(), "Savings", "savings")
        .unwrap();
    assert_eq!(a.watched_folders().unwrap()[0].account, "Savings");
    a.stop_watching().unwrap();
    assert!(a.watched_folders().unwrap().is_empty());
}

#[test]
fn what_was_filed_in_the_background_shows_in_recent_filing() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let inbox = a.inbox_folder().unwrap();
    std::fs::create_dir_all(&inbox).unwrap();
    std::fs::write(inbox.join("bill.jpg"), scan(PSE)).unwrap();
    a.scan_inbox_settled(0).unwrap();
    let log = a.filing_log().unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].source, "Inbox");
    assert_eq!(log[0].original, "bill.jpg");
    assert_eq!(log[0].filed_as.as_deref(), Some(BILL_PATH));
    // Newest first, and capped.
    for i in 0..fin_app::filing_log::MAX_ENTRIES + 5 {
        a.log_filing("Downloads", &[], &[(format!("f{i}.csv"), "no".into())]);
    }
    let log = a.filing_log().unwrap();
    assert_eq!(log.len(), fin_app::filing_log::MAX_ENTRIES);
    assert_eq!(
        log[0].original,
        format!("f{}.csv", fin_app::filing_log::MAX_ENTRIES + 4)
    );
    assert_eq!(log[0].error.as_deref(), Some("no"));
    a.clear_filing_log().unwrap();
    assert!(a.filing_log().unwrap().is_empty());
}

#[test]
fn the_tip_about_watching_folders_is_shown_once() {
    let a = fin_app::App::in_memory().unwrap();
    assert!(a.watch_tip_due().unwrap());
    a.watch_tip_shown().unwrap();
    assert!(!a.watch_tip_due().unwrap());
    a.watch_tip_shown().unwrap();
    assert!(!a.watch_tip_due().unwrap());
}
