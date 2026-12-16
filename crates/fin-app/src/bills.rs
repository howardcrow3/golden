//! Bills in the vault (scanned or downloaded): who they are from, what is owed and by when, and
//! the payment that settled each one. A bill never adds an expense of its own. The payment line
//! from the bank (Plaid, a downloaded statement or a scanned one) is the record, and the bill is
//! attached to it, so the money is counted once whichever arrives first.
use crate::receipts::TxnRef;
use crate::App;
use chrono::{Duration, NaiveDate};
use fin_db::dupes::same_payee;
use fin_ingest::bill::{parse_bill, Bill};
use serde::Serialize;
use std::collections::HashMap;

/// Vault kinds that carry an amount to pay by a date.
pub const BILL_KINDS: [&str; 2] = ["Bill", "Credit card statement"];
/// A payment may clear this many days after the due date (a late or slow payment).
const LATE_DAYS: i64 = 10;
/// With no statement date, how far before the due date a payment may come.
const EARLY_DAYS: i64 = 35;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScannedBill {
    pub document_id: i64,
    pub name: String,
    pub kind: String,
    pub biller: String,
    pub service: String,
    pub statement_date: Option<String>,
    pub due_date: Option<String>,
    pub amount_due_cents: Option<i64>,
    pub minimum_due_cents: Option<i64>,
    pub last4: Option<String>,
    /// "paid" (linked to its payment), "suggested", "due" (nothing yet, due date ahead or
    /// unknown) or "overdue".
    pub status: String,
    pub paid: Option<TxnRef>,
    pub candidates: Vec<TxnRef>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BillReport {
    pub auto_linked: usize,
    pub bills: Vec<ScannedBill>,
}

fn tref(t: &fin_db::ledger::Txn) -> TxnRef {
    TxnRef {
        id: t.id,
        day: t.day.to_string(),
        payee: t.payee.clone(),
        cents: t.amount.cents(),
    }
}

/// The days a bill's payment can clear in.
fn window(b: &Bill) -> Option<(NaiveDate, NaiveDate)> {
    match (b.statement_date, b.due_date) {
        (Some(s), Some(d)) => Some((s, d + Duration::days(LATE_DAYS))),
        (None, Some(d)) => Some((
            d - Duration::days(EARLY_DAYS),
            d + Duration::days(LATE_DAYS),
        )),
        (Some(s), None) => Some((s, s + Duration::days(EARLY_DAYS + LATE_DAYS))),
        (None, None) => None,
    }
}

impl App {
    /// Every bill in the vault with its payment, linking a payment on its own when exactly one
    /// fits: the amount due, paid between the statement date and a little after the due date, to
    /// a payee that names the biller. Anything less certain is offered to confirm. A card
    /// statement's payment may be any amount, so it is only ever suggested, never linked alone.
    pub fn match_bills(&self) -> Result<BillReport, String> {
        let db = &self.db;
        let can_link = self.require_edit().is_ok();
        let overrides = self.biller_names()?;
        let docs: Vec<_> = db
            .list_documents("")
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|d| BILL_KINDS.contains(&d.kind.as_str()))
            .collect();
        let mut links: HashMap<i64, i64> = db
            .receipt_links()
            .map_err(|e| e.to_string())?
            .into_iter()
            .collect();
        let from = NaiveDate::from_ymd_opt(1900, 1, 1).unwrap();
        let to = NaiveDate::from_ymd_opt(2999, 12, 31).unwrap();
        let txns = db.txns_between(from, to).map_err(|e| e.to_string())?;
        let by_id: HashMap<i64, &fin_db::ledger::Txn> = txns.iter().map(|t| (t.id, t)).collect();
        let today = (self.clock)();
        let mut order = docs;
        order.sort_by_key(|d| d.id);
        let mut auto_linked = 0;
        let mut bills = vec![];
        for d in order {
            let text = db
                .document_text(d.id)
                .map_err(|e| e.to_string())?
                .unwrap_or_default();
            let mut b = parse_bill(&text);
            if let Some(name) = overrides.get(&b.biller.to_lowercase()) {
                b.biller = name.clone();
            }
            let mut item = ScannedBill {
                document_id: d.id,
                name: d.name.clone(),
                kind: d.kind.clone(),
                biller: b.biller.clone(),
                service: b.service.clone(),
                statement_date: b.statement_date.map(|x| x.to_string()),
                due_date: b.due_date.map(|x| x.to_string()),
                amount_due_cents: b.amount_due.map(|m| m.cents()),
                minimum_due_cents: b.minimum_due.map(|m| m.cents()),
                last4: b.last4.clone(),
                status: "due".into(),
                paid: None,
                candidates: vec![],
            };
            if let Some(t) = links.get(&d.id).and_then(|id| by_id.get(id)) {
                item.status = "paid".into();
                item.paid = Some(tref(t));
                bills.push(item);
                continue;
            }
            let card = d.kind == "Credit card statement";
            if let Some((lo, hi)) = window(&b) {
                let taken: Vec<i64> = links.values().copied().collect();
                let named = |t: &fin_db::ledger::Txn| {
                    !b.biller.is_empty() && same_payee(&b.biller, &t.payee)
                };
                let mut cands: Vec<&fin_db::ledger::Txn> = txns
                    .iter()
                    .filter(|t| t.amount.cents() < 0 && !taken.contains(&t.id))
                    .filter(|t| t.day >= lo && t.day <= hi)
                    .filter(|t| {
                        let exact = b.amount_due.is_some_and(|a| -t.amount.cents() == a.cents());
                        // A card is often paid in part: any payment that names the card.
                        exact || (card && named(t))
                    })
                    .collect();
                cands.sort_by_key(|t| {
                    (
                        !named(t),
                        b.due_date.map(|due| (t.day - due).num_days().abs()),
                    )
                });
                cands.truncate(5);
                item.candidates = cands.iter().map(|t| tref(t)).collect();
                if let (false, [only]) = (card, cands.as_slice()) {
                    if named(only) && can_link {
                        db.link_receipt(d.id, only.id).map_err(|e| e.to_string())?;
                        links.insert(d.id, only.id);
                        item.status = "paid".into();
                        item.paid = Some(tref(only));
                        item.candidates.clear();
                        auto_linked += 1;
                        bills.push(item);
                        continue;
                    }
                }
                if !item.candidates.is_empty() {
                    item.status = "suggested".into();
                }
            }
            if item.status == "due" && b.due_date.is_some_and(|due| due < today) {
                item.status = "overdue".into();
            }
            bills.push(item);
        }
        Ok(BillReport { auto_linked, bills })
    }

    /// Confirm a bill's payment, or move it to a different one.
    pub fn link_bill(&self, document_id: i64, txn_id: i64) -> Result<(), String> {
        self.link_receipt(document_id, txn_id)
    }

    /// Undo a bill's payment link.
    pub fn unlink_bill(&self, document_id: i64) -> Result<(), String> {
        self.unlink_receipt(document_id)
    }

    /// Correct the company Golden read on a bill. The name is remembered, so this bill and every
    /// other bill (now and later) that reads the same is named this way; bills already filed are
    /// renamed in the vault and moved in the Golden folder. Returns how many bills were renamed.
    pub fn rename_biller(&self, document_id: i64, name: &str) -> Result<usize, String> {
        self.require_edit()?;
        let name = fin_ingest::bill::tidy_name(name.trim());
        if name.is_empty() || name.chars().count() > 60 {
            return Err("Enter the company's name (up to 60 letters).".into());
        }
        let text = self
            .db
            .document_text(document_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "That document isn't in the vault.".to_string())?;
        let read = parse_bill(&text).biller;
        let key = read.to_lowercase();
        let mut names = self.biller_names()?;
        if !key.is_empty() {
            names.insert(key.clone(), name.clone());
            self.db
                .set_setting(
                    BILLER_NAMES,
                    &serde_json::to_string(&names).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
        }
        let mut renamed = 0;
        for d in self.db.list_documents("").map_err(|e| e.to_string())? {
            if d.kind != "Bill" {
                continue;
            }
            let body = self
                .db
                .document_text(d.id)
                .map_err(|e| e.to_string())?
                .unwrap_or_default();
            let b = parse_bill(&body);
            let same = if key.is_empty() {
                d.id == document_id
            } else {
                b.biller.to_lowercase() == key
            };
            if !same {
                continue;
            }
            let ext = std::path::Path::new(&d.name)
                .extension()
                .map(|e| e.to_string_lossy().to_string())
                .unwrap_or_else(|| "pdf".into());
            let meta = |company: &str| fin_ingest::library::DocMeta {
                class: fin_ingest::library::DocClass::Bill,
                company: company.to_string(),
                detail: b.service.clone(),
                last4: b.last4.clone(),
                date: b.statement_date.or(b.due_date),
                year: None,
                original: d.name.clone(),
                extension: ext.clone(),
            };
            let new = meta(&name);
            let new_name = fin_ingest::library::doc_file_name(&new);
            if let Some(root) = self.library_root() {
                // The file as Golden filed it, under the name it had (or the name Golden read).
                let old_dir = root.join(fin_ingest::library::doc_folder(&meta(&current_company(
                    &d.name, &b,
                ))));
                let old = old_dir.join(&d.name);
                if old.is_file() {
                    let dir = fin_ingest::library::doc_folder(&new);
                    if let Ok(bytes) = std::fs::read(&old) {
                        if crate::library::file_at(root, &bytes, &dir, &new_name).is_ok() {
                            let _ = std::fs::remove_file(&old);
                            let _ = std::fs::remove_dir(&old_dir);
                            if let Some(up) = old_dir.parent() {
                                let _ = std::fs::remove_dir(up);
                            }
                        }
                    }
                }
            }
            self.db
                .rename_document(d.id, &new_name)
                .map_err(|e| e.to_string())?;
            renamed += 1;
        }
        Ok(renamed)
    }

    /// Names the person corrected: what Golden read (lower case) to the name they want.
    pub fn biller_names(&self) -> Result<HashMap<String, String>, String> {
        Ok(self
            .db
            .get_setting(BILLER_NAMES)
            .map_err(|e| e.to_string())?
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default())
    }
}

/// Setting holding the biller names the person corrected.
pub const BILLER_NAMES: &str = "biller_names";

/// The company a filed bill's name carries: what sits between its date and its service or the
/// word "bill" ("2026-11-14 PSE Electric bill 5678.pdf" → "PSE").
fn current_company(file_name: &str, b: &Bill) -> String {
    let stem = file_name
        .rsplit_once('.')
        .map(|(s, _)| s)
        .unwrap_or(file_name);
    // After the date: "2026-10-31 " (older names) or "2026 October 31 ".
    let words: Vec<&str> = stem.splitn(4, ' ').collect();
    let long_date = words.len() == 4
        && words[0].len() == 4
        && words[0].chars().all(|c| c.is_ascii_digit())
        && chrono::NaiveDate::parse_from_str(
            &format!("{} {} {}", words[0], words[1], words[2]),
            "%Y %B %d",
        )
        .is_ok();
    let rest = if long_date {
        words[3]
    } else {
        stem.split_once(' ').map(|(_, r)| r).unwrap_or(stem)
    };
    if rest.starts_with("bill") {
        return String::new();
    }
    let mut end = rest.rfind(" bill").unwrap_or(rest.len());
    if !b.service.is_empty() {
        if let Some(i) = rest[..end].rfind(&format!(" {}", b.service)) {
            end = i;
        }
    }
    rest[..end].trim().to_string()
}
