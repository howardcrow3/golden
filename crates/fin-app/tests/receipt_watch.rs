use fin_app::App;
use fin_core::NaiveDate;

fn app() -> App {
    App::in_memory()
        .unwrap()
        .with_clock(|| NaiveDate::from_ymd_opt(2026, 11, 20).unwrap())
}

fn receipt(shop: &str, date: &str, total: &str) -> String {
    format!("{shop}\n12 Main St\n{date} 4:32 PM\nItem one 1.00\nSUBTOTAL {total}\nTAX 0.00\nTOTAL ${total}\nVISA ****1234\nThank you")
}

fn dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("golden-receipts-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn receipts_saved_into_the_folder_are_filed_and_matched_once() {
    let mut a = app();
    a.import_statement(
        b"Date,Description,Amount\n10/17/2026,TRADER JOES #55,-24.18\n10/19/2026,SHELL OIL 5744,-41.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let d = dir("match");
    std::fs::write(
        d.join("tj.txt"),
        receipt("TRADER JOE'S #123", "10/17/2026", "24.18"),
    )
    .unwrap();
    // Not a receipt type, hidden, or empty: left alone.
    std::fs::write(d.join("notes.docx"), "x").unwrap();
    std::fs::write(d.join(".tj.txt"), "x").unwrap();
    std::fs::write(d.join("empty.pdf"), "").unwrap();

    let first = a.watch_receipts(d.to_str().unwrap()).unwrap();
    assert_eq!(first.added, 1);
    assert_eq!(first.matched, 1);
    let docs = a.vault_list("").unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].kind, "Receipt");

    // The same receipt under another name is not filed again.
    std::fs::copy(d.join("tj.txt"), d.join("tj copy.txt")).unwrap();
    let again = a.scan_receipts().unwrap().unwrap();
    assert_eq!(again.added, 0);
    assert_eq!(a.vault_list("").unwrap().len(), 1);

    // A new one arrives later.
    std::fs::write(
        d.join("shell.txt"),
        receipt("SHELL OIL", "10/19/2026", "41.00"),
    )
    .unwrap();
    let later = a.scan_receipts().unwrap().unwrap();
    assert_eq!((later.added, later.matched), (1, 1));
    let f = a.receipt_folder().unwrap().unwrap();
    assert_eq!(f.last_added, 1);
    assert_eq!(f.last_scan.as_deref(), Some("2026-11-20"));
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn a_file_that_reads_poorly_is_still_filed_as_a_receipt() {
    let a = app();
    let d = dir("poor");
    std::fs::write(d.join("photo.txt"), "smudged").unwrap();
    a.watch_receipts(d.to_str().unwrap()).unwrap();
    assert_eq!(a.vault_list("").unwrap()[0].kind, "Receipt");
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn stopping_or_a_missing_folder_does_nothing() {
    let a = app();
    assert!(a.watch_receipts("/no/such/folder").is_err());
    assert_eq!(a.scan_receipts().unwrap(), None);
    let d = dir("stop");
    a.watch_receipts(d.to_str().unwrap()).unwrap();
    a.stop_watching_receipts().unwrap();
    assert!(a.receipt_folder().unwrap().is_none());
    std::fs::write(d.join("r.txt"), receipt("SHOP", "10/17/2026", "5.00")).unwrap();
    assert_eq!(a.scan_receipts().unwrap(), None);
    assert!(a.vault_list("").unwrap().is_empty());
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn the_statements_folder_cannot_double_as_the_receipts_folder() {
    let a = app();
    let d = dir("same");
    a.watch_folder(d.to_str().unwrap(), "Checking", "checking")
        .unwrap();
    assert!(a
        .watch_receipts(d.to_str().unwrap())
        .unwrap_err()
        .contains("statements folder"));
    std::fs::remove_dir_all(&d).unwrap();
}
