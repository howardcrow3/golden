//! Scanning and auto-filing. A scan (from a scanner, a phone or the camera) or a downloaded file
//! goes into the vault, gets a full name (biller or bank and the statement date), is filed in the
//! Golden folder, and its data comes into Golden:
//!
//! - statements become transactions through the same import, matching and duplicate checks as a
//!   downloaded file or a Plaid sync, so nothing is counted twice;
//! - bills and receipts are attached to the payment that settled them, never added as spending;
//! - tax forms and paystubs keep their figures in the vault.
//!
//! The Inbox folder inside the Golden folder is where a scanner or phone app can save, and where
//! downloads can be dropped. Golden checks it while open; each file that is filed leaves the
//! Inbox (it now lives in its new place), and a file it can't file moves to "Couldn't file".
//! Everything is done on this computer.
use crate::library::file_at;
use crate::{App, ImportReport};
use fin_ingest::bill::{parse_bill, tidy_name};
use fin_ingest::docclass::{classify, Kind};
use fin_ingest::library::{doc_file_name, doc_folder, DocClass, DocMeta};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// The Inbox inside the Golden folder.
pub const INBOX: &str = "Inbox";
/// Where files that couldn't be filed are moved, inside the Inbox.
/// Setting: the scanner and settings last used.
const SCANNER: &str = "scanner_choice";

pub const COULD_NOT_FILE: &str = "Couldn't file";
/// Files taken in one look.
const PER_SCAN: usize = 20;
/// A file changed in the last few seconds may still be being written by a scanner.
const SETTLE_SECS: u64 = 5;
const TYPES: [&str; 12] = [
    "pdf", "jpg", "jpeg", "png", "heic", "heif", "tif", "tiff", "txt", "ofx", "qfx", "csv",
];

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FiledDoc {
    /// The name it came with.
    pub original: String,
    /// The name Golden gave it.
    pub name: String,
    pub kind: String,
    /// Where it was filed, relative to the Golden folder (None with no Golden folder).
    pub filed_as: Option<String>,
    pub document_id: Option<i64>,
    /// Transactions brought in from a statement.
    pub imported: Option<ImportReport>,
    /// The exact same file was filed before, so nothing was added.
    pub duplicate: bool,
    /// Something the person should know ("No transactions could be read from this statement").
    pub note: Option<String>,
    /// For one document cut out of a longer scan: which pages it was ("pages 3-4 of 7").
    pub pages: Option<String>,
    /// For one document cut out of a longer file: that file's name, and how many documents
    /// it was cut into. Each one is stored as a file of its own.
    pub split_from: Option<String>,
    pub split_count: Option<usize>,
    /// What an investment statement changed: accounts made or matched, values, holdings,
    /// activity added or already in Golden, and people it names who aren't in Family.
    pub changes: Option<crate::statement_data::StatementChanges>,
}

/// What the whole file says, for a document cut out of it that doesn't say it again: the
/// institution and the statement date (a combined brokerage statement names Fidelity and the
/// month on its cover, not on the disclosure pages at the back).
#[derive(Debug, Clone, Default)]
pub(crate) struct Whole {
    company: Option<String>,
    date: Option<chrono::NaiveDate>,
    statement: bool,
    /// "pages 40-41".
    pages: Option<String>,
    /// An investment statement read (and brought in) as a whole before it was cut up, so its
    /// parts aren't read again on their own.
    investments: Option<crate::statement_data::StatementChanges>,
    /// Filing a document again with the person's corrections (see [`crate::corrections`]):
    /// nothing is imported again, and what they entered wins over what was read.
    pub(crate) fix: Option<Refiling>,
}

/// The person's corrections for a document filed again, and what it brought in before.
#[derive(Debug, Clone, Default)]
pub(crate) struct Refiling {
    pub company: Option<String>,
    pub last4: Option<String>,
    pub date: Option<chrono::NaiveDate>,
    pub changes: Option<crate::statement_data::StatementChanges>,
}

impl Whole {
    pub(crate) fn refiling(fix: Refiling, pages: Option<String>, part: bool) -> Whole {
        Whole {
            statement: part,
            pages,
            fix: Some(fix),
            ..Whole::default()
        }
    }
}

#[derive(Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InboxReport {
    pub filed: Vec<FiledDoc>,
    /// Files moved to "Couldn't file", with the reason.
    pub failed: Vec<(String, String)>,
    /// More files are waiting for the next look.
    pub more: bool,
}

fn extension(name: &str) -> String {
    Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn tax_form(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::W2
        | Kind::Form1099Int
        | Kind::Form1099Div
        | Kind::Form1099B
        | Kind::Form1099R
        | Kind::Form1099Nec
        | Kind::SsaStatement1099
        | Kind::Form1098
        | Kind::Form1040 => Some(kind.label()),
        _ => None,
    }
}

fn statement_kind(kind: Kind, text: &str) -> Option<(&'static str, &'static str)> {
    match kind {
        Kind::CreditCardStatement => Some(("credit", "Credit card")),
        Kind::BrokerageStatement => Some(("investment", "Brokerage")),
        Kind::BankStatement if text.to_lowercase().contains("savings") => {
            Some(("savings", "Savings"))
        }
        Kind::BankStatement => Some(("checking", "Checking")),
        _ => None,
    }
}

fn first_date(text: &str) -> Option<chrono::NaiveDate> {
    text.lines()
        .find_map(|l| fin_ingest::dates::dates_in(l).first().copied())
}

/// Of two reads of one investment statement, the one that found more: more accounts with an
/// ending value, then more accounts.
fn better_statement(
    a: fin_ingest::brokerage::InvestmentStatement,
    b: fin_ingest::brokerage::InvestmentStatement,
) -> fin_ingest::brokerage::InvestmentStatement {
    let score = |s: &fin_ingest::brokerage::InvestmentStatement| {
        (
            s.accounts.iter().filter(|x| x.ending.is_some()).count(),
            s.accounts.len(),
        )
    };
    if score(&b) > score(&a) {
        b
    } else {
        a
    }
}

impl App {
    /// The Inbox folder (None without a Golden folder).
    pub fn inbox_folder(&self) -> Option<PathBuf> {
        self.library_root().map(|r| r.join(INBOX))
    }

    /// The account a statement belongs to: one already in Golden that has its last four digits
    /// or the bank's name, else a new one named for the bank, the kind and the last four.
    fn statement_account(&self, biller: &str, last4: Option<&str>, kind_label: &str) -> String {
        let accounts = self.accounts().unwrap_or_default();
        if let Some(l) = last4 {
            let with: Vec<_> = accounts.iter().filter(|a| a.name.contains(l)).collect();
            if let [only] = with.as_slice() {
                return only.name.clone();
            }
        }
        if !biller.is_empty() {
            let b = biller.to_lowercase();
            let named: Vec<_> = accounts
                .iter()
                .filter(|a| a.name.to_lowercase().contains(&b))
                .collect();
            if let [only] = named.as_slice() {
                return only.name.clone();
            }
        }
        let base = if biller.is_empty() { "Scanned" } else { biller };
        let mut name = format!("{base} {kind_label}");
        if let Some(l) = last4 {
            name.push(' ');
            name.push_str(l);
        }
        name
    }

    /// Put one scanned or downloaded file through the whole pipeline: vault, name, Golden
    /// folder, and its data into Golden. The same file twice is filed once.
    pub fn file_document(&mut self, original: &str, bytes: &[u8]) -> Result<FiledDoc, String> {
        self.file_document_if(original, bytes, false, &Whole::default())
            .map(|d| d.expect("every document is filed"))
    }

    /// [`App::file_document`]; with `only_financial`, a document that reads as none of
    /// Golden's kinds (a manual, a ticket) is left alone and `None` comes back.
    pub(crate) fn file_document_if(
        &mut self,
        original: &str,
        bytes: &[u8],
        only_financial: bool,
        whole: &Whole,
    ) -> Result<Option<FiledDoc>, String> {
        self.require_edit()?;
        let original = original.trim();
        if bytes.is_empty() {
            return Err("That file is empty.".into());
        }
        if bytes.len() > crate::vault::MAX_BYTES {
            return Err("That file is over 25 MB.".into());
        }
        let ext = extension(original);
        let mut out = FiledDoc {
            original: original.to_string(),
            name: original.to_string(),
            kind: String::new(),
            filed_as: None,
            document_id: None,
            imported: None,
            duplicate: false,
            note: None,
            pages: None,
            split_from: None,
            split_count: None,
            changes: None,
        };
        // Bank data files: straight to the statement import, which files and dedups them.
        if matches!(ext.as_str(), "ofx" | "qfx" | "csv") {
            out.kind = "Bank statement".into();
            if self.file_already_imported(bytes) {
                out.duplicate = true;
                return Ok(Some(out));
            }
            let Some((account, kind)) = crate::folder::ofx_account(bytes) else {
                return Err("A CSV file doesn't say which account it's from. Add it on the Documents page, where you pick the account, or set an account for CSV files on a watched folder.".into());
            };
            let r = self.import_file(original, bytes, &account, kind)?;
            out.filed_as = r.filed_as.clone();
            if let Some(f) = &r.filed_as {
                out.name = f.rsplit('/').next().unwrap_or(f).to_string();
            }
            out.imported = Some(r);
            return Ok(Some(out));
        }
        if let Some(id) = self
            .db
            .find_document_by_content(bytes)
            .map_err(|e| e.to_string())?
        {
            out.duplicate = true;
            out.document_id = Some(id);
            return Ok(Some(out));
        }
        let reading = self.read(bytes)?;
        let kind = classify(&reading.body);
        if only_financial && kind == Kind::Other {
            return Ok(None);
        }
        out.kind = reading.kind.to_string();
        let mut bill = parse_bill(&reading.body);
        // A part of a longer file that doesn't name its company or date takes the file's.
        if let Some(c) = whole.company.as_ref().filter(|_| !bill.known) {
            bill.biller = c.clone();
        }
        let file_date = fin_ingest::dates::date_in_file_name(original);
        bill.statement_date = bill.statement_date.or(whole.date);
        let overrides = self.biller_names()?;
        let biller = overrides
            .get(&bill.biller.to_lowercase())
            .cloned()
            .unwrap_or_else(|| bill.biller.clone());
        let mut meta = DocMeta {
            class: DocClass::Other,
            company: String::new(),
            detail: String::new(),
            last4: None,
            date: None,
            year: reading.year,
            original: original.to_string(),
            extension: if ext.is_empty() {
                "pdf".into()
            } else {
                ext.clone()
            },
        };
        // An investment statement: its accounts, values, holdings and activity, read as a whole
        // (or, for a part of a longer file, already read with the rest of it).
        let investments = if let Some(fx) = &whole.fix {
            fx.changes.clone()
        } else if let Some(all) = &whole.investments {
            // Accounts this part shows that the whole read missed are brought in from the part.
            let mut part = all.for_text(&reading.body);
            if let Some(mut st) = fin_ingest::brokerage::parse(&reading.body) {
                st.accounts
                    .retain(|a| !all.accounts.iter().any(|c| c.last4 == a.last4));
                if !st.accounts.is_empty() {
                    if st.institution.is_empty() {
                        st.institution = all.institution.clone();
                    }
                    let extra = self.import_investment_statement(&st)?;
                    part.accounts.extend(extra.accounts);
                    part.people.extend(extra.people);
                }
            }
            Some(part).filter(|c| !c.accounts.is_empty())
        } else if kind == Kind::BrokerageStatement {
            match fin_ingest::brokerage::parse(&reading.body) {
                Some(st) => Some(self.import_investment_statement(&st)?),
                None => None,
            }
        } else {
            None
        };
        if let Some(c) = investments {
            meta.date = bill
                .statement_date
                .or_else(|| {
                    c.period_end
                        .as_deref()
                        .and_then(|d| crate::parse_day(d).ok())
                })
                .or(file_date);
            meta.class = DocClass::Statement;
            // What the accounts were brought in under (a correction for one of them included).
            let corrected = self.corrected_company(c.accounts.iter().map(|a| a.last4.as_str()));
            // The institution the statement is from (its header) wins over a bank a line names
            // as where money went ("Wire to Wells Fargo" on a Fidelity statement).
            meta.company = match corrected {
                Some(name) => name,
                None if !c.institution.is_empty() => {
                    crate::statement_data::short_institution(&c.institution)
                }
                None => biller.clone(),
            };
            match c.accounts.as_slice() {
                [one] => {
                    meta.detail = one.kind.clone();
                    meta.last4 = Some(one.last4.clone());
                }
                _ => {
                    meta.detail = "Brokerage".into();
                    meta.last4 = bill.last4.clone();
                }
            }
            self.remember_file(bytes)?;
            out.changes = Some(c);
        } else if whole.investments.is_some() && kind == Kind::BrokerageStatement {
            // A page of a combined investment statement that belongs to no one account.
            meta.class = DocClass::Statement;
            meta.company = whole
                .investments
                .as_ref()
                .map(|c| crate::statement_data::short_institution(&c.institution))
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| biller.clone());
            meta.date = bill.statement_date.or(file_date);
            meta.detail = format!("statement {}", whole.pages.clone().unwrap_or_default())
                .trim()
                .to_string();
        } else if let Some((code, label)) = statement_kind(kind, &reading.body) {
            // A company the person corrected for this account number wins over the name read.
            let biller = self
                .corrected_company(bill.last4.as_deref())
                .unwrap_or(biller);
            let account = self.statement_account(&biller, bill.last4.as_deref(), label);
            let imported = if whole.fix.is_some() {
                // Filed again with corrections: its transactions are already in.
                Err(String::new())
            } else if bytes.starts_with(b"%PDF") && fin_ingest::pdf::extract_text(bytes).is_ok() {
                self.import_statement(bytes, &account, code)
            } else {
                self.import_statement_text(&reading.body, &account, code)
            };
            match imported {
                Ok(r) if r.parsed > 0 => {
                    meta.date = bill
                        .statement_date
                        .or_else(|| {
                            r.period_end
                                .as_deref()
                                .and_then(|d| crate::parse_day(d).ok())
                        })
                        .or(file_date);
                    out.imported = Some(r);
                    self.remember_file(bytes)?;
                }
                Ok(_) | Err(_) if whole.fix.is_some() => {
                    meta.date = bill.statement_date.or(file_date);
                }
                Ok(_) | Err(_) => {
                    meta.date = bill.statement_date.or(file_date);
                    out.note = Some(
                        "No transactions could be read from this statement. It's filed; import the bank's download for its transactions.".into(),
                    );
                }
            }
            meta.class = DocClass::Statement;
            // Filed by institution, then account: Statements/Fidelity/Brokerage 1094/2026.
            meta.company = if biller.is_empty() { account } else { biller };
            meta.detail = label.to_string();
            meta.last4 = bill.last4.clone();
        } else if kind == Kind::Bill {
            meta.class = DocClass::Bill;
            meta.company = biller;
            meta.detail = bill.service.clone();
            meta.last4 = bill.last4.clone();
            meta.date = bill.statement_date.or(bill.due_date);
        } else if kind == Kind::Receipt {
            let r = fin_ingest::receipt::parse_receipt(&reading.body);
            meta.class = DocClass::Receipt;
            meta.company = tidy_name(&r.merchant);
            meta.date = r.day;
        } else if kind == Kind::Paystub {
            meta.class = DocClass::Paystub;
            meta.company = bill.biller.clone();
            meta.date = first_date(&reading.body);
        } else if let Some(form) = tax_form(kind) {
            meta.class = DocClass::TaxForm(form);
            meta.company = fin_ingest::billers::find(&reading.body)
                .map(|b| b.name.to_string())
                .unwrap_or_default();
            meta.date = first_date(&reading.body);
        } else if whole.statement {
            // Pages of a combined statement that belong to no one account (its summary, the
            // notices at the back): kept with the statement, named for the pages they were.
            meta.class = DocClass::Statement;
            meta.company = whole
                .investments
                .as_ref()
                .map(|c| crate::statement_data::short_institution(&c.institution))
                .filter(|c| !c.is_empty())
                .unwrap_or(biller);
            meta.date = bill.statement_date.or(file_date);
            meta.detail = format!("statement {}", whole.pages.clone().unwrap_or_default())
                .trim()
                .to_string();
        } else if meta.date.is_none() {
            meta.date = file_date;
        }
        if let Some(fx) = &whole.fix {
            if let Some(c) = &fx.company {
                meta.company = c.clone();
            }
            if let Some(l) = &fx.last4 {
                meta.last4 = Some(l.clone());
            }
            if let Some(d) = fx.date {
                meta.date = Some(d);
            }
        }
        let name = doc_file_name(&meta);
        let doc = self.store_document(&name, bytes, reading.kind, &reading)?;
        out.document_id = Some(doc.id);
        out.name = name.clone();
        if let Some(root) = self.library_root().map(Path::to_path_buf) {
            out.filed_as = Some(
                file_at(&root, bytes, &doc_folder(&meta), &name).map_err(|e| {
                    format!("It's in the vault, but filing it in the Golden folder failed: {e}")
                })?,
            );
        }
        match kind {
            Kind::Bill | Kind::CreditCardStatement => {
                self.match_bills()?;
            }
            Kind::Receipt => {
                self.match_receipts()?;
            }
            _ => {}
        }
        Ok(Some(out))
    }

    /// One file from a watched folder (see [`crate::watch`]). With `only_financial`, a document
    /// that reads as none of Golden's kinds is left alone and `None` comes back; without it,
    /// every document is filed (a stack of bills in one PDF is cut up, as from the Inbox).
    pub fn file_watched_document(
        &mut self,
        original: &str,
        bytes: &[u8],
        only_financial: bool,
    ) -> Result<Option<Vec<FiledDoc>>, String> {
        if only_financial {
            Ok(self
                .file_document_if(original, bytes, true, &Whole::default())?
                .map(|d| vec![d]))
        } else {
            self.file_documents(original, bytes).map(Some)
        }
    }

    /// File a scan as one PDF ("Scan 2026-12-14 0915.pdf" until it is read and renamed), cut
    /// into one document per bill or statement. `pages` are JPEG pages from the camera or a
    /// scanner; a scanner that only makes PDFs hands over PDF documents instead, filed as they
    /// are. `stamp` is the local time for the name, e.g. "2026-12-14 0915".
    pub fn file_scan(&mut self, pages: &[Vec<u8>], stamp: &str) -> Result<Vec<FiledDoc>, String> {
        self.require_edit()?;
        let stamp: String = stamp
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || " -".contains(*c))
            .take(20)
            .collect();
        let name = |n: usize| {
            let base = if stamp.trim().is_empty() {
                "Scan".to_string()
            } else {
                format!("Scan {}", stamp.trim())
            };
            if n <= 1 {
                format!("{base}.pdf")
            } else {
                format!("{base} {n}.pdf")
            }
        };
        let (pdfs, jpegs): (Vec<&Vec<u8>>, Vec<&Vec<u8>>) =
            pages.iter().partition(|p| p.starts_with(b"%PDF"));
        let mut filed = vec![];
        let mut n = 0;
        if !jpegs.is_empty() || pdfs.is_empty() {
            let jpegs: Vec<Vec<u8>> = jpegs.into_iter().cloned().collect();
            let pdf = fin_ingest::scan_pdf::jpegs_to_pdf(&jpegs)?;
            n += 1;
            filed.extend(self.file_documents(&name(n), &pdf)?);
        }
        for pdf in pdfs {
            n += 1;
            filed.extend(self.file_documents(&name(n), pdf)?);
        }
        Ok(filed)
    }

    /// The scanner and settings last scanned with (JSON the desktop app writes), so the next
    /// scan is one click.
    pub fn scanner_choice(&self) -> Option<String> {
        self.db.get_setting(SCANNER).ok().flatten()
    }

    pub fn set_scanner_choice(&mut self, json: &str) -> Result<(), String> {
        serde_json::from_str::<serde_json::Value>(json).map_err(|e| e.to_string())?;
        self.db
            .set_setting(SCANNER, json)
            .map_err(|e| e.to_string())
    }

    /// The text of each page of a PDF: its text layer, or what text recognition reads in the
    /// page's pictures.
    fn read_pages(&self, pdf: &[u8]) -> Vec<String> {
        let mut texts = fin_ingest::split::page_texts(pdf);
        if texts.iter().all(|t| !t.trim().is_empty()) {
            return texts;
        }
        let Some(ocr) = self.ocr.as_deref() else {
            return texts;
        };
        let pictures = fin_ingest::scan::pictures_by_page(pdf);
        texts.resize(pictures.len().max(texts.len()), String::new());
        for (i, pics) in pictures.iter().enumerate() {
            if texts[i].trim().is_empty() {
                texts[i] = pics
                    .iter()
                    .filter_map(|p| ocr.read_image(p).ok())
                    .collect::<Vec<_>>()
                    .join("\n");
            }
        }
        texts
    }

    /// Like [`App::file_document`], but a PDF holding several documents (a stack of bills and
    /// statements scanned in one pass) is cut into one file per document first, and each is
    /// named, filed and imported on its own.
    pub fn file_documents(
        &mut self,
        original: &str,
        bytes: &[u8],
    ) -> Result<Vec<FiledDoc>, String> {
        self.require_edit()?;
        if !bytes.starts_with(b"%PDF") {
            return Ok(vec![self.file_document(original, bytes)?]);
        }
        let texts = self.read_pages(bytes);
        let groups = fin_ingest::split::split_pages(&texts);
        if groups.len() < 2 {
            return Ok(vec![self.file_document(original, bytes)?]);
        }
        let total = texts.len();
        let count = groups.len();
        let all = texts.join("\n");
        let first = parse_bill(&texts[0]);
        let mut whole = Whole {
            company: fin_ingest::billers::find(&all).map(|b| b.name.to_string()),
            date: first
                .statement_date
                .or_else(|| fin_ingest::dates::date_in_file_name(original)),
            statement: texts
                .iter()
                .any(|t| statement_kind(classify(t), t).is_some()),
            pages: None,
            investments: None,
            fix: None,
        };
        // A combined investment statement (several accounts, a summary, notices) is read as
        // one, so an account whose pages a cut separates still comes in whole and once.
        // The page texts used for cutting put a label and its figure on different lines, so the
        // statement is read from the whole file's text, the same reader each part gets; the
        // page texts are the fallback when that reader can't open the file.
        if classify(&all) == Kind::BrokerageStatement {
            let read = |t: &str| fin_ingest::brokerage::parse(t).filter(|s| !s.accounts.is_empty());
            let full = fin_ingest::pdf::extract_text(bytes).ok();
            let st = match (full.as_deref().and_then(read), read(&all)) {
                (Some(a), Some(b)) => Some(better_statement(a, b)),
                (a, b) => a.or(b),
            };
            if let Some(st) = st {
                if !st.institution.is_empty() {
                    // The statement's own institution (its header), not a bank a line names.
                    whole.company = Some(crate::statement_data::short_institution(&st.institution));
                }
                whole.investments = Some(self.import_investment_statement(&st)?);
            }
        }
        let mut out = vec![];
        for g in groups {
            let part = fin_ingest::split::pdf_pages(bytes, g.clone())?;
            let pages = if g.len() == 1 {
                format!("page {}", g.start + 1)
            } else {
                format!("pages {}-{}", g.start + 1, g.end)
            };
            whole.pages = Some(pages.clone());
            let mut d = self
                .file_document_if(original, &part, false, &whole)?
                .expect("every document is filed");
            d.pages = Some(format!("{pages} of {total}"));
            d.split_from = Some(original.to_string());
            d.split_count = Some(count);
            out.push(d);
        }
        Ok(out)
    }

    /// File everything new in the Inbox. `Ok(None)` without a Golden folder or when editing is
    /// locked, so a timer can call it quietly.
    pub fn scan_inbox(&mut self) -> Result<Option<InboxReport>, String> {
        self.scan_inbox_settled(SETTLE_SECS)
    }

    /// [`App::scan_inbox`], leaving alone files changed in the last `settle` seconds.
    pub fn scan_inbox_settled(&mut self, settle: u64) -> Result<Option<InboxReport>, String> {
        let Some(inbox) = self.inbox_folder() else {
            return Ok(None);
        };
        if self.require_edit().is_err() {
            return Ok(None);
        }
        if std::fs::create_dir_all(&inbox).is_err() {
            return Ok(None);
        }
        let now = std::time::SystemTime::now();
        let mut files: Vec<PathBuf> = std::fs::read_dir(&inbox)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| TYPES.contains(&e.to_ascii_lowercase().as_str()))
            })
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| !n.starts_with('.') && !n.starts_with('~'))
            })
            .filter(|p| {
                settle == 0
                    || std::fs::metadata(p)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|m| now.duration_since(m).ok())
                        .is_some_and(|age| age.as_secs() >= settle)
            })
            .collect();
        files.sort();
        let mut report = InboxReport::default();
        for (i, p) in files.into_iter().enumerate() {
            if i >= PER_SCAN {
                report.more = true;
                break;
            }
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let result = std::fs::read(&p)
                .map_err(|e| e.to_string())
                .and_then(|bytes| self.file_documents(&name, &bytes));
            match result {
                Ok(docs) => {
                    // Filed (or an exact copy was filed before): it leaves the Inbox.
                    let _ = std::fs::remove_file(&p);
                    report.filed.extend(docs);
                }
                Err(e) => {
                    let dir = inbox.join(COULD_NOT_FILE);
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::fs::rename(&p, dir.join(&name));
                    report.failed.push((name, e));
                }
            }
        }
        self.log_filing(INBOX, &report.filed, &report.failed);
        Ok(Some(report))
    }
}
