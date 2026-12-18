//! Scanning and auto-filing: scans and downloads go into the vault, get full names, are filed
//! in the Golden folder, and their data comes in once, whatever else brought it in first.
use fin_app::App;
use fin_core::NaiveDate;
use fin_ingest::ocr::Ocr;
use std::path::Path;
use std::sync::Arc;

/// A stand-in for the system's text recognition: every picture "reads" as the text after the
/// JPEG marker, so a test can make a scan of any document.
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

const CHASE: &str = "JPMorgan Chase Bank, N.A.\nChecking statement\nAccount number 000123454821\nStatement period 10/01/2026 - 10/31/2026\nBeginning balance $1,000.00\n10/01 PAYROLL ACME 5,000.00 6,000.00\n10/06 CAFE LUNCH 18.40 5,981.60\nEnding balance $5,981.60\n";

fn txn_count(a: &App) -> usize {
    a.all_transactions("2000-01-01", "2100-01-01")
        .unwrap()
        .len()
}

#[test]
fn a_scanned_bill_is_named_filed_and_matched_to_its_payment_without_adding_spending() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let inbox = a.inbox_folder().unwrap();
    std::fs::create_dir_all(&inbox).unwrap();
    std::fs::write(inbox.join("Scan 0001.jpg"), scan(PSE)).unwrap();

    let r = a.scan_inbox_settled(0).unwrap().unwrap();
    assert_eq!(r.filed.len(), 1, "{r:?}");
    let doc = &r.filed[0];
    assert_eq!(doc.kind, "Bill");
    assert_eq!(
        doc.name,
        "2026 November 14 Puget Sound Energy Electric bill 5678.jpg"
    );
    assert_eq!(
        doc.filed_as.as_deref(),
        Some("Bills/Puget Sound Energy/2026/2026 November 14 Puget Sound Energy Electric bill 5678.jpg")
    );
    assert!(root.path().join(doc.filed_as.as_ref().unwrap()).exists());
    assert!(!inbox.join("Scan 0001.jpg").exists(), "it leaves the Inbox");
    assert_eq!(txn_count(&a), 0, "a bill is not spending");

    let bills = a.match_bills().unwrap().bills;
    assert_eq!(bills[0].status, "due");
    assert_eq!(bills[0].amount_due_cents, Some(14_237));
    assert_eq!(bills[0].due_date.as_deref(), Some("2026-12-05"));

    // The payment arrives from the bank: linked to the bill, and counted once.
    a.import_statement(
        b"Date,Description,Amount\n11/30/2026,PUGET SOUND ENERGY WEB PMT,-142.37\n12/01/2026,CAFE,-4.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let after = a.match_bills().unwrap();
    assert_eq!(after.auto_linked, 1);
    assert_eq!(after.bills[0].status, "paid");
    assert_eq!(after.bills[0].paid.as_ref().unwrap().cents, -14_237);
    assert_eq!(txn_count(&a), 2);
}

#[test]
fn a_scanned_statement_brings_its_transactions_in_once_whatever_comes_first() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let r = a.file_document("IMG_2041.jpg", &scan(CHASE)).unwrap();
    assert_eq!(r.kind, "Bank statement");
    let imported = r
        .imported
        .as_ref()
        .expect("transactions read from the scan");
    assert_eq!(imported.added, 2);
    assert_eq!(imported.account, "Chase Checking 4821");
    assert_eq!(
        r.filed_as.as_deref(),
        Some("Statements/Chase/Checking 4821/2026/2026 October 31 Chase Checking 4821.jpg")
    );
    // The same scan again: nothing new.
    let again = a.file_document("IMG_2042.jpg", &scan(CHASE)).unwrap();
    assert!(again.duplicate);
    // The bank's own download of the same month: its lines are already there.
    let csv = a
        .import_statement(
            b"Date,Description,Amount\n10/01/2026,PAYROLL ACME,5000.00\n10/06/2026,CAFE LUNCH,-18.40\n",
            "Chase Checking 4821",
            "checking",
        )
        .unwrap();
    assert_eq!(csv.added, 0);
    assert_eq!(csv.skipped_duplicates, 2);
    assert_eq!(txn_count(&a), 2);
}

#[test]
fn a_downloaded_statement_after_the_scan_matches_the_existing_account_by_last_four() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    a.import_statement(
        b"Date,Description,Amount\n10/01/2026,PAYROLL ACME,5000.00\n",
        "My checking 4821",
        "checking",
    )
    .unwrap();
    let r = a.file_document("scan.jpg", &scan(CHASE)).unwrap();
    let imported = r.imported.unwrap();
    assert_eq!(imported.account, "My checking 4821");
    assert_eq!(imported.added, 1, "only the cafe line is new");
    assert_eq!(txn_count(&a), 2);
}

#[test]
fn ofx_downloads_are_imported_and_csv_files_wait_for_an_account() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let inbox = a.inbox_folder().unwrap();
    std::fs::create_dir_all(&inbox).unwrap();
    let ofx = "OFXHEADER:100\n<OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS><BANKACCTFROM><ACCTID>00123456784821<ACCTTYPE>CHECKING</BANKACCTFROM><BANKTRANLIST>\n<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261006<TRNAMT>-18.40<FITID>1<NAME>TAQUERIA</STMTTRN>\n</BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>";
    std::fs::write(inbox.join("download.qfx"), ofx).unwrap();
    std::fs::write(
        inbox.join("export.csv"),
        "Date,Description,Amount\n10/01/2026,X,-1.00\n",
    )
    .unwrap();
    let r = a.scan_inbox_settled(0).unwrap().unwrap();
    assert_eq!(r.filed.len(), 1);
    assert_eq!(r.filed[0].imported.as_ref().unwrap().added, 1);
    assert_eq!(r.failed.len(), 1);
    assert!(r.failed[0].1.contains("which account"));
    assert!(inbox.join("Couldn't file").join("export.csv").exists());
    // Dropping the same download again adds nothing.
    std::fs::write(inbox.join("download (1).qfx"), ofx).unwrap();
    let r = a.scan_inbox_settled(0).unwrap().unwrap();
    assert!(r.filed[0].duplicate);
    assert_eq!(txn_count(&a), 1);
}

#[test]
fn receipts_tax_forms_and_unknown_papers_go_to_their_own_folders() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let receipt = a
        .file_document(
            "IMG_1.jpg",
            &scan("TRADER JOE'S\n10/17/2026 4:32 PM\nSUBTOTAL 4.78\nTOTAL $4.78\nThank you"),
        )
        .unwrap();
    assert_eq!(
        receipt.filed_as.as_deref(),
        Some("Receipts/2026/2026 October 17 Trader Joe's receipt.jpg")
    );
    let w2 = a
        .file_document(
            "w2.txt",
            b"Fidelity Investments\nForm W-2 Wage and Tax Statement 2025\nWages, tips, other compensation 85,000.00\n",
        )
        .unwrap();
    assert_eq!(
        w2.filed_as.as_deref(),
        Some("Tax/2025/2025 Fidelity W-2.txt")
    );
    let other = a.file_document("Recipe.txt", b"a recipe for soup").unwrap();
    assert_eq!(other.filed_as.as_deref(), Some("Other/Undated/Recipe.txt"));
    // A photo that can't be read is still kept, under its own name.
    let blank = a.file_document("Photo.jpg", &scan("   ")).unwrap();
    assert_eq!(blank.kind, "Document");
    assert_eq!(blank.filed_as.as_deref(), Some("Other/Undated/Photo.jpg"));
    assert_eq!(a.vault_list("").unwrap().len(), 4);
    assert_eq!(txn_count(&a), 0);
}

#[test]
fn without_a_golden_folder_documents_still_go_in_the_vault() {
    let mut a = App::in_memory().unwrap();
    assert!(a.inbox_folder().is_none());
    assert!(a.scan_inbox().unwrap().is_none());
    let r = a.file_document("bill.txt", PSE.as_bytes()).unwrap();
    assert!(r.filed_as.is_none());
    assert!(r.document_id.is_some());
}

#[test]
fn files_still_being_written_are_left_for_the_next_look() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let inbox = a.inbox_folder().unwrap();
    std::fs::create_dir_all(&inbox).unwrap();
    std::fs::write(inbox.join("Scan.jpg"), scan(PSE)).unwrap();
    let r = a.scan_inbox_settled(3600).unwrap().unwrap();
    assert!(r.filed.is_empty());
    assert!(inbox.join("Scan.jpg").exists());
}

#[test]
fn unsure_payments_are_suggested_and_unpaid_bills_go_overdue() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    // Due before "today" (2026-11-20) with nothing paid: overdue.
    let old = PSE
        .replace("Due Date 12/05/2026", "Due Date 11/10/2026")
        .replace("Nov 14, 2026", "Oct 14, 2026");
    a.file_document("old.jpg", &scan(&old)).unwrap();
    assert_eq!(a.match_bills().unwrap().bills[0].status, "overdue");
    // A card statement: a payment naming the card is offered, never linked on its own.
    let card = "Capital One\nVenture Card ending in 4821\nStatement Closing Date 11/01/2026\nNew Balance $2,413.09\nMinimum Payment Due $35.00\nPayment Due Date Nov 26, 2026\nCredit Limit $10,000.00";
    let r = a.file_document("card.jpg", &scan(card)).unwrap();
    assert_eq!(r.kind, "Credit card statement");
    a.import_statement(
        b"Date,Description,Amount\n11/15/2026,CAPITAL ONE ONLINE PMT,-500.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let report = a.match_bills().unwrap();
    let card = report
        .bills
        .iter()
        .find(|b| b.biller == "Capital One")
        .unwrap();
    assert_eq!(card.status, "suggested");
    assert_eq!(card.candidates[0].cents, -50_000);
    assert_eq!(report.auto_linked, 0);
    // Confirming it links it.
    a.link_bill(card.document_id, card.candidates[0].id)
        .unwrap();
    let card = a
        .match_bills()
        .unwrap()
        .bills
        .into_iter()
        .find(|b| b.biller == "Capital One")
        .unwrap();
    assert_eq!(card.status, "paid");
}

/// A JPEG-shaped page whose "text" the stand-in OCR reads after the frame header.
fn camera_page(text: &str) -> Vec<u8> {
    let mut b = vec![
        0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x06, 0x72, 0x04, 0xFB,
    ];
    b.extend_from_slice(&[0x03, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
    b.extend_from_slice(text.as_bytes());
    b
}

#[test]
fn camera_pages_become_one_pdf_that_is_read_named_and_filed() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let pages = vec![camera_page(PSE), camera_page("Page 2 of 2\nUsage history")];
    let r = a.file_scan(&pages, "2026-12-14 0915").unwrap();
    assert_eq!(r.len(), 1, "a bill and its second page stay one document");
    let r = &r[0];
    assert_eq!(r.original, "Scan 2026-12-14 0915.pdf");
    assert_eq!(r.kind, "Bill");
    assert_eq!(
        r.name,
        "2026 November 14 Puget Sound Energy Electric bill 5678.pdf"
    );
    let filed = std::fs::read(root.path().join(r.filed_as.as_ref().unwrap())).unwrap();
    assert!(filed.starts_with(b"%PDF"));
    assert_eq!(fin_ingest::scan::page_pictures(&filed), pages);
    assert!(a.file_scan(&[], "x").is_err());
}

#[test]
fn a_transaction_entered_by_hand_merges_with_the_scanned_statement() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    a.import_statement(
        b"Date,Description,Amount\n10/01/2026,PAYROLL ACME,5000.00\n",
        "Chase Checking 4821",
        "checking",
    )
    .unwrap();
    let acct = a.accounts().unwrap()[0].id;
    let id = a
        .add_transaction(
            acct,
            "2026-10-05",
            -1_840,
            "Lunch with Sam",
            Some("Dining"),
            "team lunch",
        )
        .unwrap();
    let rows = a.all_transactions("2026-01-01", "2026-12-31").unwrap();
    assert!(rows.iter().find(|r| r.id == id).unwrap().by_hand);
    let r = a.file_document("scan.jpg", &scan(CHASE)).unwrap();
    assert_eq!(
        r.imported.unwrap().added,
        0,
        "both lines were already in Golden"
    );
    let rows = a.all_transactions("2026-01-01", "2026-12-31").unwrap();
    assert_eq!(rows.len(), 2);
    let merged = rows.iter().find(|r| r.id == id).unwrap();
    assert_eq!(merged.payee, "CAFE LUNCH");
    assert_eq!(merged.category.as_deref(), Some("Dining"));
    assert_eq!(merged.note, "team lunch");
    assert!(!merged.by_hand);
    assert!(a
        .add_transaction(acct, "2026-10-05", 0, "x", None, "")
        .is_err());
    assert!(a
        .add_transaction(acct, "2026-10-05", -5, " ", None, "")
        .is_err());
    assert!(a
        .add_transaction(9999, "2026-10-05", -5, "x", None, "")
        .is_err());
}

#[test]
fn a_corrected_biller_name_renames_the_bill_and_is_used_next_time() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let water = "Statement\nCASCADE WTR DIST\nAccount # 00-4471\nService period 10/01/2026 - 10/31/2026\nTotal amount due\n$61.20\nPlease pay by 11/20/2026";
    let first = a.file_document("scan1.jpg", &scan(water)).unwrap();
    assert_eq!(
        first.filed_as.as_deref(),
        Some("Bills/Cascade WTR Dist/2026/2026 October 31 Cascade WTR Dist bill 4471.jpg")
    );
    let n = a
        .rename_biller(first.document_id.unwrap(), "Cascade Water District")
        .unwrap();
    assert_eq!(n, 1);
    let moved = root.path().join(
        "Bills/Cascade Water District/2026/2026 October 31 Cascade Water District bill 4471.jpg",
    );
    assert!(moved.exists());
    assert!(!root.path().join(first.filed_as.unwrap()).exists());
    assert!(
        !root.path().join("Bills/Cascade WTR Dist").exists(),
        "the empty folder goes"
    );
    assert_eq!(
        a.vault_list("").unwrap()[0].name,
        "2026 October 31 Cascade Water District bill 4471.jpg"
    );
    assert_eq!(
        a.match_bills().unwrap().bills[0].biller,
        "Cascade Water District"
    );
    // Next month's bill reads the same and gets the corrected name straight away.
    let next = water.replace("10/01/2026 - 10/31/2026", "11/01/2026 - 11/30/2026");
    let second = a.file_document("scan2.jpg", &scan(&next)).unwrap();
    assert_eq!(
        second.name,
        "2026 November 30 Cascade Water District bill 4471.jpg"
    );
    assert!(a.rename_biller(first.document_id.unwrap(), "  ").is_err());
}

#[test]
fn bills_downloaded_into_a_watched_folder_are_filed_and_other_files_left_alone() {
    let root = tempfile::tempdir().unwrap();
    let downloads = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    std::fs::write(downloads.path().join("bill.jpg"), scan(PSE)).unwrap();
    std::fs::write(
        downloads.path().join("holiday.jpg"),
        scan("a photo of the beach"),
    )
    .unwrap();
    a.watch_folder(&downloads.path().to_string_lossy(), "", "checking")
        .unwrap();
    a.scan_watched();
    let docs = a.vault_list("").unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].kind, "Bill");
    assert!(root
        .path()
        .join("Bills/Puget Sound Energy/2026/2026 November 14 Puget Sound Energy Electric bill 5678.jpg")
        .exists());
    assert!(
        downloads.path().join("bill.jpg").exists(),
        "the download stays"
    );
    // Looked at once: a second pass adds nothing.
    a.scan_watched();
    assert_eq!(a.vault_list("").unwrap().len(), 1);
}

const VERIZON: &str = "Verizon\nAccount number 555-0001-0042\nBill date Nov 9, 2026\nWireless service\nTotal amount due $88.10\nPay by Dec 5, 2026";

#[test]
fn a_stack_of_bills_scanned_in_one_pass_is_cut_into_separate_documents() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let pages = vec![
        camera_page(PSE),
        camera_page("Usage history\nkWh by month"),
        camera_page(VERIZON),
        camera_page(CHASE),
    ];
    let pdf = fin_ingest::scan_pdf::jpegs_to_pdf(&pages).unwrap();
    let inbox = a.inbox_folder().unwrap();
    std::fs::create_dir_all(&inbox).unwrap();
    std::fs::write(inbox.join("Feeder scan.pdf"), &pdf).unwrap();
    let r = a.scan_inbox_settled(0).unwrap().unwrap();
    let names: Vec<_> = r.filed.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "2026 November 14 Puget Sound Energy Electric bill 5678.pdf",
            "2026 November 9 Verizon Phone bill 0042.pdf",
            "2026 October 31 Chase Checking 4821.pdf",
        ]
    );
    assert_eq!(r.filed[0].pages.as_deref(), Some("pages 1-2 of 4"));
    assert!(r
        .filed
        .iter()
        .all(|d| d.split_from.as_deref() == Some("Feeder scan.pdf") && d.split_count == Some(3)));
    // The log says what happened: which file each came out of, its pages and where it is.
    let log = a.filing_log().unwrap();
    assert_eq!(log.len(), 3);
    assert!(log
        .iter()
        .all(|e| e.split_from.as_deref() == Some("Feeder scan.pdf")));
    let pse_path = log
        .iter()
        .find(|e| e.name.contains("Puget"))
        .and_then(|e| e.path.clone())
        .unwrap();
    assert!(std::path::Path::new(&pse_path).is_file());
    assert!(pse_path.starts_with(&root.path().to_string_lossy().to_string()));
    assert_eq!(r.filed[1].pages.as_deref(), Some("page 3 of 4"));
    // Each part holds its own pages.
    let pse = std::fs::read(root.path().join(r.filed[0].filed_as.as_ref().unwrap())).unwrap();
    assert_eq!(fin_ingest::scan::page_pictures(&pse), pages[0..2].to_vec());
    // The statement's transactions came in; the bills added no spending.
    assert_eq!(r.filed[2].imported.as_ref().unwrap().added, 2);
    assert_eq!(txn_count(&a), 2);
    assert_eq!(a.vault_list("").unwrap().len(), 3);
    assert!(!inbox.join("Feeder scan.pdf").exists());
    // Scanning the same stack again files nothing new.
    std::fs::write(inbox.join("Feeder scan again.pdf"), &pdf).unwrap();
    let again = a.scan_inbox_settled(0).unwrap().unwrap();
    assert!(again.filed.iter().all(|d| d.duplicate));
    assert_eq!(a.vault_list("").unwrap().len(), 3);
}

#[test]
fn a_scanner_stack_is_filed_straight_from_the_scan() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    // A scanner that makes JPEG pages, a whole stack in one pass.
    let pages = vec![camera_page(PSE), camera_page(VERIZON)];
    let r = a.file_scan(&pages, "2026-12-14 1830").unwrap();
    assert_eq!(r.len(), 2);
    // Each part keeps the scan's own name and says it was cut out of it.
    assert!(r.iter().all(|d| d.original == "Scan 2026-12-14 1830.pdf"
        && d.split_from.as_deref() == Some("Scan 2026-12-14 1830.pdf")
        && d.split_count == Some(2)));
    // A scanner that only makes PDFs: each PDF is filed (and cut) on its own.
    let pdf = fin_ingest::scan_pdf::jpegs_to_pdf(&[camera_page(CHASE)]).unwrap();
    let r = a.file_scan(&[pdf], "2026-12-14 1831").unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].original, "Scan 2026-12-14 1831.pdf");
    assert_eq!(r[0].name, "2026 October 31 Chase Checking 4821.pdf");
}

#[test]
fn the_last_scanner_used_is_remembered() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    assert_eq!(a.scanner_choice(), None);
    let choice = r#"{"id":"escl:http://192.168.1.20/eSCL","source":"feeder","duplex":true}"#;
    a.set_scanner_choice(choice).unwrap();
    assert_eq!(a.scanner_choice().as_deref(), Some(choice));
    assert!(a.set_scanner_choice("not json").is_err());
}

const FIDELITY_1: &str = "Fidelity Investments\nINVESTMENT REPORT\nJanuary 1, 2026 - January 31, 2026\nAccount Number: X12-341094\nBeginning Account Value $10,000.00\nHoldings";
const FIDELITY_2: &str = "INVESTMENT REPORT\nJanuary 1, 2026 - January 31, 2026\nAccount Number: Y98-762388\nBeginning Account Value $5,000.00\nHoldings";
const NOTICES: &str =
    "Important information about your accounts\nPage 1 of 1\nAdditional disclosures";

#[test]
fn a_combined_brokerage_statement_is_cut_by_account_and_named_by_date_institution_and_account() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let pages = vec![
        camera_page(FIDELITY_1),
        camera_page(FIDELITY_2),
        camera_page(NOTICES),
    ];
    let pdf = fin_ingest::scan_pdf::jpegs_to_pdf(&pages).unwrap();
    let r = a.file_documents("Statement01312026 (2).pdf", &pdf).unwrap();
    let filed: Vec<_> = r.iter().map(|d| d.filed_as.clone().unwrap()).collect();
    assert_eq!(
        filed,
        vec![
            "Statements/Fidelity/Brokerage 1094/2026/2026 January 31 Fidelity Brokerage 1094.pdf",
            "Statements/Fidelity/Brokerage 2388/2026/2026 January 31 Fidelity Brokerage 2388.pdf",
            // The notices at the back name no account: kept with the statement, by their pages.
            "Statements/Fidelity/2026/2026 January 31 Fidelity statement page 3.pdf",
        ]
    );
    assert!(r.iter().all(|d| d.original == "Statement01312026 (2).pdf"
        && d.split_count == Some(3)
        && !d.name.contains("part")));
    for f in &filed {
        assert!(root.path().join(f).is_file(), "{f} is stored on its own");
    }
}

#[test]
fn a_download_with_no_date_inside_takes_the_date_in_its_name() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let undated = "Fidelity Investments\nINVESTMENT REPORT\nAccount Number: X12-341094\nHoldings";
    let pdf = fin_ingest::scan_pdf::jpegs_to_pdf(&[camera_page(undated)]).unwrap();
    let d = a.file_document("Statement02282026.pdf", &pdf).unwrap();
    assert_eq!(
        d.filed_as.as_deref(),
        Some(
            "Statements/Fidelity/Brokerage 1094/2026/2026 February 28 Fidelity Brokerage 1094.pdf"
        )
    );
}

#[test]
fn only_files_inside_the_golden_folder_can_be_opened() {
    let root = tempfile::tempdir().unwrap();
    let a = app(root.path());
    std::fs::create_dir_all(root.path().join("Tax/2025")).unwrap();
    std::fs::write(root.path().join("Tax/2025/W-2.pdf"), b"x").unwrap();
    assert_eq!(
        a.filed_file("Tax/2025/W-2.pdf").unwrap(),
        root.path().join("Tax/2025/W-2.pdf")
    );
    assert!(a.filed_file("../outside.pdf").is_err());
    assert!(a.filed_file("/etc/passwd").is_err());
    assert!(a.filed_file("Tax/2025/missing.pdf").is_err());
    assert!(a.filed_file("").is_err());
}

#[test]
fn a_hand_entered_transaction_can_be_corrected_until_the_bank_copy_arrives() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    a.import_statement(
        b"Date,Description,Amount\n10/01/2026,PAYROLL ACME,5000.00\n",
        "Chase Checking 4821",
        "checking",
    )
    .unwrap();
    let acct = a.accounts().unwrap()[0].id;
    let id = a
        .add_transaction(
            acct,
            "2026-10-04",
            -1_500,
            "Farmers mkt",
            Some("Groceries"),
            "",
        )
        .unwrap();
    a.update_manual_transaction(id, acct, "2026-10-05", -1_840, "Farmers market")
        .unwrap();
    let rows = a.all_transactions("2026-01-01", "2026-12-31").unwrap();
    let r = rows.iter().find(|r| r.id == id).unwrap();
    assert_eq!(
        (r.day.as_str(), r.amount_cents, r.payee.as_str()),
        ("2026-10-05", -1_840, "Farmers market")
    );
    assert_eq!(r.category.as_deref(), Some("Groceries"));
    assert!(r.by_hand);
    // Bad input is refused and changes nothing.
    assert!(a
        .update_manual_transaction(id, acct, "2026-10-05", 0, "x")
        .is_err());
    assert!(a
        .update_manual_transaction(id, acct, "2026-10-05", -5, " ")
        .is_err());
    assert!(a
        .update_manual_transaction(id, 9999, "2026-10-05", -5, "x")
        .is_err());
    // A line from the statement keeps the bank's values.
    let bank = rows.iter().find(|r| !r.by_hand).unwrap().id;
    assert!(a
        .update_manual_transaction(bank, acct, "2026-10-01", -1, "x")
        .is_err());
}
