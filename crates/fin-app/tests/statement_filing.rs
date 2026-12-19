//! Adding an investment statement as a document (a download, the Inbox, a scan) brings in its
//! accounts, values, holdings and activity, says what changed, and adding it again changes
//! nothing.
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

/// The combined statement as scanned pages, one per printed page.
fn combined_scan() -> Vec<u8> {
    scan_of(COMBINED)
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

#[test]
fn a_combined_statement_creates_its_accounts_and_says_what_changed() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let filed = a
        .file_documents("Statement01312026.pdf", &combined_scan())
        .unwrap();
    a.log_filing("Added", &filed, &[]);
    assert!(filed.iter().all(|d| d.note.is_none()), "{filed:#?}");
    let accounts = a.accounts().unwrap();
    let names: Vec<&str> = accounts.iter().map(|x| x.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Fidelity Brokerage 0645",
            "Fidelity Joint brokerage 8397",
            "Fidelity Roth IRA 2388"
        ]
    );
    let balances: Vec<i64> = accounts.iter().map(|x| x.balance_cents).collect();
    assert_eq!(balances, [5_123_456, 2_050_000, 10_191_976]);
    // Every account shows up once among the documents' changes, on the part that holds it.
    let mut shown: Vec<String> = filed
        .iter()
        .filter_map(|d| d.changes.as_ref())
        .flat_map(|c| c.accounts.iter().map(|x| x.last4.clone()))
        .collect();
    shown.sort();
    assert_eq!(shown, ["0645", "2388", "8397"]);
    let first = filed
        .iter()
        .find_map(|d| {
            d.changes
                .as_ref()
                .filter(|c| c.accounts.iter().any(|x| x.last4 == "0645"))
        })
        .unwrap();
    assert!(first.accounts[0].created);
    assert_eq!(first.accounts[0].added, 6);
    assert!(first.people.iter().any(|p| p.name == "Jordan Sample"));
    // The Documents screen's list carries the same.
    assert!(a.filing_log().unwrap().iter().any(|e| e.changes.is_some()));

    // The same statement downloaded again: nothing new anywhere.
    let mut bytes = combined_scan();
    bytes.extend_from_slice(b"\n% downloaded again\n");
    let again = a
        .file_documents("Statement01312026 (2).pdf", &bytes)
        .unwrap();
    assert_eq!(a.accounts().unwrap().len(), 3);
    let added: usize = again
        .iter()
        .filter_map(|d| d.changes.as_ref())
        .flat_map(|c| c.accounts.iter().map(|x| x.added))
        .sum();
    assert_eq!(added, 0);
    assert_eq!(a.holdings().unwrap().len(), 6);
}

#[test]
fn undoing_a_combined_statement_takes_it_all_back_out() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let filed = a
        .file_documents("Statement01312026.pdf", &combined_scan())
        .unwrap();
    let id = filed
        .iter()
        .find_map(|d| d.changes.as_ref())
        .unwrap()
        .id
        .clone();
    assert!(a.undo_statement_import(&id).unwrap());
    assert!(a.accounts().unwrap().is_empty());
    assert!(a.holdings().unwrap().is_empty());
}

#[test]
fn a_statement_cut_into_parts_is_read_once_as_a_whole() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    // Without "Page 3 of 12" on its pages, Golden cuts it where the account number changes.
    let text: String = COMBINED
        .lines()
        .map(|l| match l.find(" Page ") {
            Some(i) if l.starts_with("INVESTMENT REPORT") => &l[..i],
            _ => l,
        })
        .collect::<Vec<_>>()
        .join("\n");
    let filed = a
        .file_documents("Statement01312026.pdf", &scan_of(&text))
        .unwrap();
    assert!(filed.len() > 1, "{filed:#?}");
    assert!(filed.iter().all(|d| d.note.is_none()), "{filed:#?}");
    assert_eq!(a.accounts().unwrap().len(), 3);
    let mut shown: Vec<String> = filed
        .iter()
        .filter_map(|d| d.changes.as_ref())
        .flat_map(|c| c.accounts.iter().map(|x| x.last4.clone()))
        .collect();
    shown.sort();
    assert_eq!(shown, ["0645", "2388", "8397"]);
    // One import for the whole file, so one undo takes it all back.
    let ids: std::collections::BTreeSet<String> = filed
        .iter()
        .filter_map(|d| d.changes.as_ref().map(|c| c.id.clone()))
        .collect();
    assert_eq!(ids.len(), 1);
}

#[test]
fn the_list_of_just_added_documents_says_when_an_import_was_undone() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    let filed = a
        .file_documents("Statement01312026.pdf", &combined_scan())
        .unwrap();
    a.log_filing("Added", &filed, &[]);
    let id = filed
        .iter()
        .find_map(|d| d.changes.as_ref())
        .unwrap()
        .id
        .clone();
    a.undo_statement_import(&id).unwrap();
    let log = a.filing_log().unwrap();
    let c = log.iter().find_map(|e| e.changes.as_ref()).unwrap();
    assert!(c.undone);
}

/// A text PDF of `text`, one page per printed page, where a line's figures are set as their
/// own run at the right of the line, as a broker's PDF sets its tables. Read page by page,
/// such a page puts "Ending Account Value" and "$51,234.56" on lines of their own.
fn text_pdf_of(text: &str) -> Vec<u8> {
    let mut pages: Vec<Vec<&str>> = vec![];
    for l in text.lines() {
        if l.starts_with("INVESTMENT REPORT January") && !pages.is_empty() {
            pages.push(vec![]);
        }
        if pages.is_empty() {
            pages.push(vec![]);
        }
        pages.last_mut().unwrap().push(l);
    }
    let esc = |s: &str| {
        s.replace('\\', "\\\\")
            .replace('(', "\\(")
            .replace(')', "\\)")
    };
    let mut objs: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        String::new(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ];
    let mut kids = vec![];
    for p in &pages {
        let mut content = String::from("BT /F1 8 Tf\n");
        for (i, l) in p.iter().enumerate() {
            let y = 770 - (i as i32) * 10;
            let (label, figs) = match l.find('$') {
                Some(at) if at > 0 => (&l[..at], &l[at..]),
                _ => (*l, ""),
            };
            content.push_str(&format!(
                "1 0 0 1 20 {y} Tm ({}) Tj\n",
                esc(label.trim_end())
            ));
            if !figs.is_empty() {
                content.push_str(&format!("1 0 0 1 380 {y} Tm ({}) Tj\n", esc(figs)));
            }
        }
        content.push_str("ET");
        let content_id = objs.len() + 1;
        objs.push(format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            content.len(),
            content
        ));
        kids.push(objs.len() + 1);
        objs.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents {content_id} 0 R /Resources << /Font << /F1 3 0 R >> >> >>"
        ));
    }
    objs[1] = format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kids.iter()
            .map(|k| format!("{k} 0 R"))
            .collect::<Vec<_>>()
            .join(" "),
        kids.len()
    );
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = vec![];
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n{}\nendobj\n", i + 1, o).as_bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offsets {
        out.extend(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn a_downloaded_combined_statement_brings_in_every_account_and_its_value() {
    let root = tempfile::tempdir().unwrap();
    let mut a = app(root.path());
    // Cut where the account changes, as Golden does with a broker's report.
    let text: String = COMBINED
        .lines()
        .map(|l| match l.find(" Page ") {
            Some(i) if l.starts_with("INVESTMENT REPORT") => &l[..i],
            _ => l,
        })
        .collect::<Vec<_>>()
        .join("\n");
    let pdf = text_pdf_of(&text);
    // The page-by-page text really does lose the figures beside the labels.
    let pages = fin_ingest::split::page_texts(&pdf).join("\n");
    let paged = fin_ingest::brokerage::parse(&pages);
    assert!(
        paged
            .as_ref()
            .is_none_or(|s| s.accounts.iter().all(|x| x.ending.is_none())),
        "{paged:#?}"
    );
    let filed = a.file_documents("Statement01312026.pdf", &pdf).unwrap();
    let accounts = a.accounts().unwrap();
    let mut got: Vec<(String, i64)> = accounts
        .iter()
        .map(|x| (x.name.clone(), x.balance_cents))
        .collect();
    got.sort();
    assert_eq!(
        got,
        [
            ("Fidelity Brokerage 0645".to_string(), 5_123_456),
            ("Fidelity Joint brokerage 8397".to_string(), 2_050_000),
            ("Fidelity Roth IRA 2388".to_string(), 10_191_976)
        ],
        "{filed:#?}"
    );
    // Every part is filed under Fidelity, never under a bank a line names.
    for d in &filed {
        let f = d.filed_as.as_deref().unwrap_or_default();
        assert!(f.contains("/Fidelity/"), "{f}");
    }
}
