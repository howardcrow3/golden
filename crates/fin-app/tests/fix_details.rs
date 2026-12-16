//! "Fix details" on a filed document: the person's company, account number and date win, the
//! file is renamed and moved, the accounts the statement made take the right name, nothing is
//! imported twice, and the company is remembered for the next statement for that account.
use fin_app::corrections::DocFix;
use fin_app::App;
use fin_core::NaiveDate;
use fin_ingest::ocr::Ocr;
use std::path::Path;
use std::sync::Arc;

struct FakeOcr;
impl Ocr for FakeOcr {
    fn read_image(&self, bytes: &[u8]) -> Result<String, String> {
        Ok(String::from_utf8_lossy(&bytes[21..]).to_string())
    }
}

fn camera_page(text: &str) -> Vec<u8> {
    let mut b = vec![
        0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x06, 0x72, 0x04, 0xFB,
    ];
    b.extend_from_slice(&[0x03, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
    b.extend_from_slice(text.as_bytes());
    b
}

fn app(root: &Path) -> App {
    let mut a = App::in_memory()
        .unwrap()
        .with_clock(|| NaiveDate::from_ymd_opt(2026, 2, 10).unwrap())
        .with_library(Some(root.to_path_buf()));
    a.set_ocr(Some(Arc::new(FakeOcr)));
    a
}

const COMBINED: &str = include_str!("../../fin-ingest/testdata/fidelity_combined.txt");

/// The combined statement without "Page 3 of 12", so Golden cuts it into one file per account.
fn split_scan() -> Vec<u8> {
    split_scan_of(COMBINED)
}

fn split_scan_of(text: &str) -> Vec<u8> {
    let text: String = text
        .lines()
        .map(|l| match l.find(" Page ") {
            Some(i) if l.starts_with("INVESTMENT REPORT") => &l[..i],
            _ => l,
        })
        .collect::<Vec<_>>()
        .join("\n");
    scan_of(&text)
}

fn scan_of(text: &str) -> Vec<u8> {
    let mut pages = vec![];
    let mut cur = String::new();
    for l in text.lines() {
        if l.starts_with("INVESTMENT REPORT January") && !cur.is_empty() {
            pages.push(std::mem::take(&mut cur));
        }
        cur.push_str(l);
        cur.push('\n');
    }
    pages.push(cur);
    let jpegs: Vec<Vec<u8>> = pages.iter().map(|p| camera_page(p)).collect();
    fin_ingest::scan_pdf::jpegs_to_pdf(&jpegs).unwrap()
}

fn fix(company: &str, last4: &str, date: &str) -> DocFix {
    let some = |s: &str| (!s.is_empty()).then(|| s.to_string());
    DocFix {
        company: some(company),
        last4: some(last4),
        date: some(date),
    }
}

/// File the combined statement and return the Recent filing path of the part for `last4`.
fn filed_part(a: &mut App, bytes: &[u8], last4: &str) -> String {
    let filed = a.file_documents("Statement01312026.pdf", bytes).unwrap();
    a.log_filing("Added", &filed, &[]);
    filed
        .iter()
        .find(|d| {
            d.changes
                .as_ref()
                .is_some_and(|c| c.accounts.iter().any(|x| x.last4 == last4))
        })
        .and_then(|d| d.filed_as.clone())
        .unwrap()
}

#[test]
fn fixing_the_company_renames_the_file_and_the_accounts_it_made() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let old = filed_part(&mut a, &split_scan(), "0645");
    let txns = a
        .transactions("2000-01-01", "2100-01-01", false)
        .unwrap()
        .len();

    let e = a
        .fix_filed_document(&old, &fix("Northwind Investments", "", ""))
        .unwrap();
    let new = e.filed_as.clone().unwrap();
    assert_ne!(new, old);
    assert!(new.contains("Northwind Investments"), "{new}");
    assert!(root.path().join(&new).is_file());
    assert!(!root.path().join(&old).exists());
    assert!(e.note.unwrap().contains("Northwind Investments"));

    // Only the account this part made is renamed; nothing is imported again.
    let names: Vec<String> = a.accounts().unwrap().into_iter().map(|x| x.name).collect();
    assert!(
        names.contains(&"Northwind Brokerage 0645".to_string()),
        "{names:?}"
    );
    assert!(
        names.contains(&"Fidelity Roth IRA 2388".to_string()),
        "{names:?}"
    );
    assert_eq!(a.accounts().unwrap().len(), 3);
    assert_eq!(
        a.transactions("2000-01-01", "2100-01-01", false)
            .unwrap()
            .len(),
        txns
    );

    // Recent filing shows the fixed entry once, under its new path and name.
    let log = a.filing_log().unwrap();
    assert_eq!(
        log.iter()
            .filter(|x| x.filed_as.as_deref() == Some(new.as_str()))
            .count(),
        1
    );
    assert!(log
        .iter()
        .all(|x| x.filed_as.as_deref() != Some(old.as_str())));
    let c = log
        .iter()
        .find(|x| x.filed_as.as_deref() == Some(new.as_str()))
        .and_then(|x| x.changes.clone())
        .unwrap();
    assert_eq!(c.accounts[0].name, "Northwind Brokerage 0645");

    // Undo still takes everything back out.
    assert!(a.undo_statement_import(&c.id).unwrap());
    assert!(a.accounts().unwrap().is_empty());
}

#[test]
fn the_next_statement_for_that_account_comes_in_under_the_corrected_name() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let old = filed_part(&mut a, &split_scan(), "0645");
    let e = a
        .fix_filed_document(&old, &fix("Northwind Investments", "", ""))
        .unwrap();
    assert_eq!(a.statement_corrections().len(), 1);
    a.undo_statement_import(&e.changes.unwrap().id).unwrap();

    // The same statement again (as if next month's): 0645 is made under the corrected name.
    // (Different pages, so not the same files.)
    let bytes = split_scan_of(&COMBINED.replace(
        "Account # Z23-450645",
        "Account # Z23-450645\nYour new address is on file.",
    ));
    let again = filed_part(&mut a, &bytes, "0645");
    assert!(again.contains("Northwind Investments"), "{again}");
    let names: Vec<String> = a.accounts().unwrap().into_iter().map(|x| x.name).collect();
    assert!(
        names.contains(&"Northwind Brokerage 0645".to_string()),
        "{names:?}"
    );
    // A statement is from one company, so its other accounts come in under it too.
    assert!(
        names.contains(&"Northwind Joint brokerage 8397".to_string()),
        "{names:?}"
    );

    // Forgotten, it's read as before.
    assert!(a.forget_statement_correction("0645").unwrap());
    assert!(!a.forget_statement_correction("0645").unwrap());
    assert!(a.statement_corrections().is_empty());
}

#[test]
fn fixing_the_date_renames_the_file_only() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let old = filed_part(&mut a, &split_scan(), "2388");
    let e = a
        .fix_filed_document(&old, &fix("", "", "2026-02-28"))
        .unwrap();
    let new = e.filed_as.unwrap();
    assert_ne!(new, old);
    assert!(new.contains("February"), "{new}");
    assert!(a.statement_corrections().is_empty());
    assert_eq!(a.accounts().unwrap().len(), 3);
}

#[test]
fn says_what_is_wrong_with_a_fix() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let old = filed_part(&mut a, &split_scan(), "2388");
    assert_eq!(
        a.fix_filed_document(&old, &fix("", "23", "")).unwrap_err(),
        "Enter the account's last four digits."
    );
    assert_eq!(
        a.fix_filed_document(&old, &fix("", "", "")).unwrap_err(),
        "Enter what to change."
    );
    assert_eq!(
        a.fix_filed_document(&old, &fix("", "", "Feb 30"))
            .unwrap_err(),
        "Enter the statement date as YYYY-MM-DD."
    );
    assert!(a
        .fix_filed_document("Statements/Nowhere/x.pdf", &fix("Acme", "", ""))
        .is_err());
}

#[test]
fn after_a_fix_the_next_statement_updates_the_same_accounts() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let old = filed_part(&mut a, &split_scan(), "0645");
    a.fix_filed_document(&old, &fix("Northwind Investments", "", ""))
        .unwrap();
    let bytes = split_scan_of(&COMBINED.replace(
        "Account # Z23-450645",
        "Account # Z23-450645\nYour new address is on file.",
    ));
    filed_part(&mut a, &bytes, "0645");
    assert_eq!(
        a.accounts().unwrap().len(),
        3,
        "{:?}",
        a.accounts().unwrap()
    );
}
