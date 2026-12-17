//! A full copy of the person's own data as one JSON file. Works in every licence state.
//! The licence token and the database key are never included.
use crate::{parse_day, App};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use fin_core::Money;
use fin_db::documents::NewDoc;
use fin_db::ledger::NewTxn;
use fin_db::owners::Owner;
use fin_db::sides::{Side, SideBy};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Everything the person entered. Left out: the licence and trial, bank sign-in tokens, and
/// things that belong to one computer (folder paths, the local model, files already imported).
const INCLUDED_SETTINGS: [&str; 31] = [
    "spending.needs",
    "budget.kinds",
    "refine.kept",
    "smart_rules",
    "household",
    "prior_year_tax",
    "estimated_payments",
    "schedule_c_map",
    "budgets.business",
    "budgets.owners",
    "business_enabled",
    "side_rules",
    "split_rules",
    "budgets",
    "user_rules",
    "goals",
    "debt_terms",
    "paydown",
    "withholding",
    "scenarios",
    "investments.holdings",
    "watch_lists",
    "closed_months",
    "progress.baseline",
    "progress.journal",
    "plan_vs_actual",
    "cancel_marks",
    "biller_names",
    "dashboard.layout",
    "past_balances",
    "estate_documents",
];

impl App {
    /// Every account, transaction and saved setting, as pretty JSON.
    pub fn backup_json(&self) -> Result<String, String> {
        let names: std::collections::HashMap<i64, String> = self
            .db
            .accounts()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(id, n, _, _)| (id.0, n))
            .collect();
        let institutions = self.db.account_institutions().map_err(|e| e.to_string())?;
        let accounts: Vec<Value> = self
            .accounts()?
            .into_iter()
            .map(|a| json!({"name": a.name, "kind": a.kind, "balanceCents": a.balance_cents, "openingCents": a.opening_cents, "institution": institutions.get(&a.id), "side": a.side, "owner": a.owner, "amountsReversed": a.amounts_reversed}))
            .collect();
        let mut txns = self
            .db
            .txns_between(parse_day("1900-01-01")?, parse_day("2200-01-01")?)
            .map_err(|e| e.to_string())?;
        txns.sort_by(|a, b| a.day.cmp(&b.day).then(a.id.cmp(&b.id)));
        // Where each line lands in the file, so a receipt can name the line it paid for.
        let position: std::collections::HashMap<i64, usize> =
            txns.iter().enumerate().map(|(i, t)| (t.id, i)).collect();
        let documents = self.backup_documents(&position)?;
        let extras = self.db.txn_extras().map_err(|e| e.to_string())?;
        let splits = self.db.all_sided_splits().map_err(|e| e.to_string())?;
        let sides = self.db.txn_sides().map_err(|e| e.to_string())?;
        let side_by = self.db.txn_side_by().map_err(|e| e.to_string())?;
        let line_owners = self.db.txn_owners().map_err(|e| e.to_string())?;
        let part_owners = self.db.split_owners().map_err(|e| e.to_string())?;
        let merchants = self.db.txn_merchants().map_err(|e| e.to_string())?;
        let hidden = self.db.hidden_ids().map_err(|e| e.to_string())?;
        let transactions: Vec<Value> = txns
            .into_iter()
            .map(|t| {
                let mut row = json!({
                    "day": t.day.format("%Y-%m-%d").to_string(),
                    "account": names.get(&t.account.0).cloned().unwrap_or_default(),
                    "payee": t.payee,
                    "memo": t.memo,
                    "amountCents": t.amount.cents(),
                    "category": t.category,
                });
                if let Some(m) = merchants.get(&t.id) {
                    row["merchant"] = json!(m);
                }
                if hidden.contains(&t.id) {
                    row["hidden"] = json!(true);
                }
                if let Some((note, tags)) = extras.get(&t.id) {
                    row["note"] = json!(note);
                    row["tags"] = json!(tags);
                }
                if let Some(side) = sides.get(&t.id) {
                    row["side"] = json!(side.as_str());
                    if let Some(by) = side_by.get(&t.id) {
                        row["sideBy"] = json!(by.as_str());
                    }
                }
                if let Some(o) = line_owners.get(&t.id) {
                    row["owner"] = json!(o.as_str());
                }
                if let Some(parts) = splits.get(&t.id) {
                    let owners = part_owners.get(&t.id);
                    row["splits"] = parts
                        .iter()
                        .enumerate()
                        .map(|(i, (c, n, side))| {
                            let mut p = match side {
                                Some(s) => json!({"category": c, "cents": n, "side": s.as_str()}),
                                None => json!({"category": c, "cents": n}),
                            };
                            if let Some(Some(o)) = owners.and_then(|o| o.get(i)) {
                                p["owner"] = json!(o.as_str());
                            }
                            p
                        })
                        .collect();
                }
                row
            })
            .collect();
        let mut settings = serde_json::Map::new();
        for key in INCLUDED_SETTINGS {
            if let Some(raw) = self.db.get_setting(key).map_err(|e| e.to_string())? {
                // Stored as JSON text; embed it as real JSON.
                settings.insert(
                    key.into(),
                    serde_json::from_str(&raw).unwrap_or(Value::String(raw)),
                );
            }
        }
        let doc = json!({
            "app": "Golden",
            "backupVersion": 1,
            "exportedOn": (self.clock)().format("%Y-%m-%d").to_string(),
            "accounts": accounts,
            "transactions": transactions,
            "settings": settings,
            "documents": documents,
        });
        serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())
    }

    /// Write the backup into `dir` as `golden-backup-<date>.json` (numbered if it exists).
    pub fn export_backup(&self, dir: &Path) -> Result<PathBuf, String> {
        let json = self.backup_json()?;
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let base = format!("golden-backup-{}", (self.clock)().format("%Y-%m-%d"));
        let mut path = dir.join(format!("{base}.json"));
        let mut n = 2;
        while path.exists() {
            path = dir.join(format!("{base} ({n}).json"));
            n += 1;
        }
        std::fs::write(&path, json).map_err(|e| e.to_string())?;
        Ok(path)
    }

    /// Merge a backup made by `backup_json` into this database. Transactions already here are
    /// skipped (so restoring twice changes nothing), and a saved setting is only filled in when
    /// this database doesn't have one yet, so existing work is never overwritten.
    ///
    /// The whole file is read and checked before anything is written, so a damaged backup is
    /// refused without leaving half of it behind.
    pub fn restore_backup(&mut self, text: &str) -> Result<RestoreReport, String> {
        self.require_edit()?;
        let v: Value = serde_json::from_str(text)
            .map_err(|_| "That file isn't a Golden backup (it isn't valid JSON).".to_string())?;
        if v["app"] != "Golden" {
            return Err("That file isn't a Golden backup.".into());
        }
        match v["backupVersion"].as_i64() {
            Some(1) => {}
            Some(n) => return Err(format!("This backup is version {n}; this copy of Golden reads version 1. Update Golden and try again.")),
            None => return Err("That file isn't a Golden backup (no version).".into()),
        }

        // Read and check everything first; nothing below this block fails on the file's
        // contents, only on the database itself.
        let people = self.people_map(&v)?;
        let mut accounts = vec![];
        for a in v["accounts"].as_array().into_iter().flatten() {
            let name = a["name"]
                .as_str()
                .ok_or("A backed-up account has no name.")?;
            accounts.push(AccountIn {
                name,
                kind: a["kind"].as_str().unwrap_or("checking"),
                // The institution also holds a hand-entered holding's label, such as "Vehicle".
                institution: a["institution"].as_str().filter(|s| !s.is_empty()),
                opening: a["openingCents"].as_i64(),
                side: a["side"].as_str().and_then(|s| Side::parse(s).ok()),
                owner: people.owner(a["owner"].as_str()),
                reversed: a["amountsReversed"].as_bool(),
            });
        }
        let mut lines = vec![];
        let mut skipped_closed = 0;
        for (at, t) in v["transactions"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let day = parse_day(t["day"].as_str().unwrap_or_default())?;
            let cents = t["amountCents"]
                .as_i64()
                .ok_or("A backed-up transaction has no amount.")?;
            // A closed month is locked: a restore leaves it as it is, like an import is refused.
            if self.is_month_closed(day)? {
                skipped_closed += 1;
                continue;
            }
            let splits: Vec<&Value> = t["splits"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|p| p["category"].is_string() && p["cents"].is_i64())
                .collect();
            lines.push(LineIn {
                at,
                account: t["account"].as_str().unwrap_or_default(),
                day,
                cents,
                payee: t["payee"].as_str().unwrap_or_default(),
                memo: t["memo"].as_str().unwrap_or_default(),
                category: t["category"].as_str(),
                note: t["note"].as_str().unwrap_or_default(),
                tags: t["tags"].as_str().unwrap_or_default(),
                merchant: t["merchant"].as_str(),
                hidden: t["hidden"].as_bool().unwrap_or(false),
                parts: splits
                    .iter()
                    .map(|p| {
                        (
                            p["category"].as_str().unwrap_or_default().to_string(),
                            p["cents"].as_i64().unwrap_or_default(),
                            p["side"].as_str().and_then(|s| Side::parse(s).ok()),
                        )
                    })
                    .collect(),
                part_owners: splits
                    .iter()
                    .map(|p| people.owner(p["owner"].as_str()))
                    .collect(),
                side: t["side"].as_str().and_then(|s| Side::parse(s).ok()),
                side_by: t["sideBy"].as_str().and_then(|s| SideBy::parse(s).ok()),
                owner: people.owner(t["owner"].as_str()),
            });
        }
        let mut documents = vec![];
        for d in v["documents"].as_array().into_iter().flatten() {
            let name = d["name"]
                .as_str()
                .filter(|n| !n.trim().is_empty())
                .ok_or("A backed-up document has no name.")?;
            let content = BASE64
                .decode(d["content"].as_str().unwrap_or_default())
                .map_err(|_| format!("The backed-up document \"{name}\" is damaged."))?;
            documents.push(DocIn {
                name,
                kind: d["kind"].as_str().unwrap_or("Document"),
                year: d["year"].as_i64().and_then(|y| i32::try_from(y).ok()),
                added: d["added"].as_str().unwrap_or_default(),
                fields: match &d["fields"] {
                    Value::Null => "[]".to_string(),
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                },
                body: d["body"].as_str().unwrap_or_default(),
                content,
                receipt_for: d["receiptFor"].as_u64().map(|i| i as usize),
            });
        }
        let settings: Vec<(&str, String)> = INCLUDED_SETTINGS
            .iter()
            .filter_map(|key| Some((*key, v["settings"].get(*key)?)))
            .map(|(key, saved)| {
                // A value that wasn't JSON (such as the empty value of a cleared setting) was
                // backed up as a string; put back the text itself, not a quoted copy.
                let text = match saved {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                (key, text)
            })
            .collect();

        // Write.
        let mut ids = std::collections::HashMap::new();
        for a in &accounts {
            let existed = self
                .db
                .accounts()
                .map_err(|e| e.to_string())?
                .iter()
                .any(|(_, n, _, _)| n == a.name);
            let id = if existed {
                self.db
                    .find_or_add_account(a.name, a.kind)
                    .map_err(|e| e.to_string())?
            } else {
                self.db
                    .add_account(a.name, a.kind, a.institution, None)
                    .map_err(|e| e.to_string())?
            };
            // A starting balance and the rest come back only for accounts this copy didn't
            // have: never overwrite what someone has typed here.
            if !existed {
                if let Some(c) = a.opening {
                    self.db.set_opening(id, c).map_err(|e| e.to_string())?;
                }
                if let Some(side) = a.side {
                    self.db
                        .set_account_side(id, side)
                        .map_err(|e| e.to_string())?;
                }
                if let Some(o) = &a.owner {
                    self.db
                        .set_account_owner(id, o)
                        .map_err(|e| e.to_string())?;
                }
                if a.reversed.is_some() {
                    self.db
                        .set_amounts_reversed(id, a.reversed)
                        .map_err(|e| e.to_string())?;
                }
            }
            ids.insert(a.name.to_string(), id);
        }
        let mut rows = Vec::with_capacity(lines.len());
        for t in &lines {
            let id = match ids.get(t.account) {
                Some(id) => *id,
                None => {
                    let id = self
                        .db
                        .find_or_add_account(t.account, "checking")
                        .map_err(|e| e.to_string())?;
                    ids.insert(t.account.to_string(), id);
                    id
                }
            };
            rows.push(NewTxn {
                account: id,
                day: t.day,
                amount: Money::from_cents(t.cents),
                payee: t.payee.to_string(),
                memo: t.memo.to_string(),
                category: t.category.map(String::from),
                stream: None,
            });
        }
        let summary = self.db.import_batch(&rows).map_err(|e| e.to_string())?;
        let txn_ids = self.restore_txn_extras(&lines, &rows)?;
        // A refund and its purchase are paired after every import; a restore is one too, or
        // both would count again in income and spending.
        self.mark_refunds()?;
        let mut restored = vec![];
        for (key, text) in &settings {
            if self
                .db
                .get_setting(key)
                .map_err(|e| e.to_string())?
                .is_none()
            {
                self.db.set_setting(key, text).map_err(|e| e.to_string())?;
                restored.push(key.to_string());
            }
        }
        let by_position: std::collections::HashMap<usize, i64> = lines
            .iter()
            .zip(&txn_ids)
            .filter_map(|(t, id)| Some((t.at, (*id)?)))
            .collect();
        let documents_restored = self.restore_documents(&documents, &by_position)?;
        self.load_saved_rules();
        self.apply_category_aliases();
        // Restored smart rules run on lines that arrive later, not on the restored ones.
        self.mark_rules_seen()?;
        // The household may have just come back: the cloud must keep those names out too.
        self.refresh_ai_names();
        self.refresh_interpreter();
        Ok(RestoreReport {
            accounts: ids.len(),
            added: summary.added,
            skipped_duplicates: summary.skipped,
            skipped_closed,
            settings_restored: restored,
            documents_restored,
            unmatched_people: people.unmatched(),
        })
    }
}

/// A backed-up account, read and checked.
struct AccountIn<'a> {
    name: &'a str,
    kind: &'a str,
    institution: Option<&'a str>,
    opening: Option<i64>,
    side: Option<Side>,
    owner: Option<Owner>,
    reversed: Option<bool>,
}

/// A backed-up transaction, read and checked. `at` is its place in the file.
struct LineIn<'a> {
    at: usize,
    account: &'a str,
    day: chrono::NaiveDate,
    cents: i64,
    payee: &'a str,
    memo: &'a str,
    category: Option<&'a str>,
    note: &'a str,
    tags: &'a str,
    merchant: Option<&'a str>,
    hidden: bool,
    parts: Vec<(String, i64, Option<Side>)>,
    part_owners: Vec<Option<Owner>>,
    side: Option<Side>,
    /// Who set the side (a rule or the person), when the backup says.
    side_by: Option<SideBy>,
    owner: Option<Owner>,
}

/// A backed-up vault document, read and checked.
struct DocIn<'a> {
    name: &'a str,
    kind: &'a str,
    year: Option<i32>,
    added: &'a str,
    fields: String,
    body: &'a str,
    content: Vec<u8>,
    /// The place in the file of the transaction this receipt paid for.
    receipt_for: Option<usize>,
}

/// Who the backup's people are here. Person ids are random per database, so a backup's owner
/// ids mean nothing in a database that already has its own household: each backed-up person
/// is matched to one here by id, then by name, then by place in the list when both lists are
/// the same length.
struct People {
    /// Backed-up person id to the id here.
    ids: std::collections::HashMap<String, String>,
    /// The backed-up people with no one here to match, in the backup's order.
    unmatched: Vec<(String, String)>,
}

impl People {
    /// The owner here for a backed-up owner: `None` (follow the account, or joint) when it
    /// names no one here.
    fn owner(&self, raw: Option<&str>) -> Option<Owner> {
        match Owner::parse(raw?).ok()? {
            Owner::Joint => Some(Owner::Joint),
            Owner::Person(id) => self.ids.get(&id).cloned().map(Owner::Person),
        }
    }

    fn unmatched(&self) -> Vec<String> {
        self.unmatched
            .iter()
            .map(|(_, name)| name.clone())
            .collect()
    }
}

impl App {
    fn people_map(&self, v: &Value) -> Result<People, String> {
        let saved: Vec<(String, String)> = v["settings"]["household"]["people"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| {
                Some((
                    p["id"].as_str()?.trim().to_string(),
                    p["name"].as_str().unwrap_or_default().to_string(),
                ))
            })
            .filter(|(id, _)| !id.is_empty())
            .collect();
        let mut map = People {
            ids: Default::default(),
            unmatched: vec![],
        };
        if !self.household_is_saved()? {
            // The backed-up household is restored as it is, ids and all.
            for (id, _) in &saved {
                map.ids.insert(id.clone(), id.clone());
            }
            return Ok(map);
        }
        let here: Vec<(String, String)> = self
            .household()?
            .people
            .into_iter()
            .map(|p| (p.id, p.name))
            .collect();
        let mut taken = vec![false; here.len()];
        let mut found: Vec<Option<usize>> = vec![None; saved.len()];
        let same_name = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
        let rules: [&dyn Fn(usize, usize) -> bool; 3] = [
            &|i, j| saved[i].0 == here[j].0,
            &|i, j| !saved[i].1.trim().is_empty() && same_name(&saved[i].1, &here[j].1),
            &|i, j| saved.len() == here.len() && i == j,
        ];
        for rule in rules {
            for (i, slot) in found.iter_mut().enumerate() {
                if slot.is_some() {
                    continue;
                }
                if let Some(j) = (0..here.len()).find(|j| !taken[*j] && rule(i, *j)) {
                    taken[j] = true;
                    *slot = Some(j);
                }
            }
        }
        for (i, f) in found.into_iter().enumerate() {
            match f {
                Some(j) => {
                    map.ids.insert(saved[i].0.clone(), here[j].0.clone());
                }
                None => map.unmatched.push(saved[i].clone()),
            }
        }
        Ok(map)
    }

    /// Every vault document, oldest first, with its file as base64.
    fn backup_documents(
        &self,
        position: &std::collections::HashMap<i64, usize>,
    ) -> Result<Vec<Value>, String> {
        let links: std::collections::HashMap<i64, i64> = self
            .db
            .receipt_links()
            .map_err(|e| e.to_string())?
            .into_iter()
            .collect();
        let mut docs = self.db.list_documents("").map_err(|e| e.to_string())?;
        docs.sort_by_key(|d| d.id);
        let mut out = vec![];
        for d in docs {
            let Some((_, content)) = self.db.get_document(d.id).map_err(|e| e.to_string())? else {
                continue;
            };
            let body = self
                .db
                .document_text(d.id)
                .map_err(|e| e.to_string())?
                .unwrap_or_default();
            out.push(json!({
                "name": d.name,
                "kind": d.kind,
                "year": d.year,
                "added": d.added,
                "fields": serde_json::from_str::<Value>(&d.fields).unwrap_or(Value::String(d.fields)),
                "body": body,
                "content": BASE64.encode(content),
                "receiptFor": links.get(&d.id).and_then(|t| position.get(t)),
            }));
        }
        Ok(out)
    }

    /// Put back vault documents this database doesn't have yet (same name and bytes), and a
    /// receipt's match where the document has none. Returns how many documents were added.
    fn restore_documents(
        &self,
        docs: &[DocIn],
        txn_at: &std::collections::HashMap<usize, i64>,
    ) -> Result<usize, String> {
        let mut added = 0;
        let mut linked: std::collections::HashSet<i64> = self
            .db
            .receipt_links()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(d, _)| d)
            .collect();
        for d in docs {
            let id = match self
                .db
                .find_document(d.name, &d.content)
                .map_err(|e| e.to_string())?
            {
                Some(id) => id,
                None => {
                    added += 1;
                    self.db
                        .add_document(&NewDoc {
                            name: d.name,
                            kind: d.kind,
                            year: d.year,
                            added: d.added,
                            fields: &d.fields,
                            body: d.body,
                            content: &d.content,
                        })
                        .map_err(|e| e.to_string())?
                        .id
                }
            };
            if let Some(txn) = d.receipt_for.and_then(|at| txn_at.get(&at)) {
                if linked.insert(id) {
                    self.db.link_receipt(id, *txn).map_err(|e| e.to_string())?;
                }
            }
        }
        Ok(added)
    }

    /// Put back each restored transaction's note, tags, split, hand-set side and owner. Like
    /// settings, they are only filled in where the transaction here has none, so restoring
    /// twice changes nothing. Returns each line's id here (`None` when it was matched to a
    /// differently described line already here).
    fn restore_txn_extras(
        &self,
        saved: &[LineIn],
        rows: &[NewTxn],
    ) -> Result<Vec<Option<i64>>, String> {
        let have_extras = self.db.txn_extras().map_err(|e| e.to_string())?;
        let have_splits = self.db.all_splits().map_err(|e| e.to_string())?;
        let have_sides = self.db.txn_sides().map_err(|e| e.to_string())?;
        let have_owners = self.db.txn_owners().map_err(|e| e.to_string())?;
        let have_merchants = self.db.txn_merchants().map_err(|e| e.to_string())?;
        let mut copies: std::collections::HashMap<(i64, String, i64, &str, &str), usize> =
            Default::default();
        let mut ids = Vec::with_capacity(rows.len());
        for (t, row) in saved.iter().zip(rows) {
            let n = copies
                .entry((
                    row.account.0,
                    row.day.to_string(),
                    row.amount.cents(),
                    row.payee.as_str(),
                    row.memo.as_str(),
                ))
                .or_insert(0);
            let copy = *n;
            *n += 1;
            // A row matched to a differently described one already here keeps what it has.
            let id = self.db.imported_id(row, copy).map_err(|e| e.to_string())?;
            ids.push(id);
            let Some(id) = id else {
                continue;
            };
            if t.merchant.is_some() && !have_merchants.contains_key(&id) {
                self.db
                    .set_txn_merchant(id, t.merchant)
                    .map_err(|e| e.to_string())?;
            }
            if t.hidden {
                self.db
                    .set_txn_hidden(id, true)
                    .map_err(|e| e.to_string())?;
            }
            if (!t.note.is_empty() || !t.tags.is_empty()) && !have_extras.contains_key(&id) {
                self.db
                    .set_txn_note_tags(id, t.note, t.tags)
                    .map_err(|e| e.to_string())?;
            }
            let parts = &t.parts;
            let adds_up = parts.len() >= 2
                && parts.iter().map(|(_, c, _)| *c).sum::<i64>() == row.amount.cents()
                && parts.iter().all(|(c, _, _)| !c.trim().is_empty());
            if adds_up && !have_splits.contains_key(&id) {
                self.db
                    .set_sided_splits(id, parts)
                    .map_err(|e| e.to_string())?;
                if t.part_owners.iter().any(Option::is_some) {
                    self.db
                        .set_split_owners(id, &t.part_owners)
                        .map_err(|e| e.to_string())?;
                }
            }
            if t.owner.is_some() && !have_owners.contains_key(&id) {
                self.db
                    .set_txn_owner(id, t.owner.as_ref())
                    .map_err(|e| e.to_string())?;
            }
            if t.side.is_some() && !have_sides.contains_key(&id) {
                match t.side_by {
                    Some(by) => self.db.set_txn_side_by(id, t.side, by),
                    None => self.db.set_txn_side(id, t.side),
                }
                .map_err(|e| e.to_string())?;
            }
        }
        Ok(ids)
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RestoreReport {
    pub accounts: usize,
    pub added: usize,
    pub skipped_duplicates: usize,
    /// Lines left out because their month is closed here.
    pub skipped_closed: usize,
    pub settings_restored: Vec<String>,
    /// Vault documents added (ones already here are left alone).
    pub documents_restored: usize,
    /// People in the backup with no one in this household to match; what they owned is
    /// restored as joint.
    pub unmatched_people: Vec<String>,
}
