//! Browsing transactions and teaching the app categories. Corrections are remembered as rules
//! (saved in the database) and applied to other transactions that still have no category.
use crate::{parse_day, App};
use fin_ledger::rules::Rule;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const RULES_KEY: &str = "user_rules";
const MAX_ROWS: usize = 500;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TxnRow {
    pub id: i64,
    pub day: String,
    pub payee: String,
    pub memo: String,
    pub amount_cents: i64,
    pub category: Option<String>,
    pub account: String,
    /// Your own note.
    pub note: String,
    /// Your own tags.
    pub tags: Vec<String>,
    /// Empty unless the line is split across categories.
    pub splits: Vec<SplitPart>,
    /// A purchase and its full refund are paired and both left out of spending and income.
    pub refunded: bool,
    /// Money back for part of a purchase: it lowers spending instead of counting as income.
    pub partial_refund: bool,
    /// "personal" or "business": the side the line counts on.
    pub side: String,
    /// The side was set by hand on this line, rather than coming from its account.
    pub side_by_hand: bool,
    /// "joint" or the household person id this line belongs to.
    pub owner: String,
    /// The owner was set by hand on this line, rather than coming from its account.
    pub owner_by_hand: bool,
    /// The merchant name to show instead of the bank's text, if one was set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub merchant: Option<String>,
    /// Left out of spending, income and budgets (still in the balance).
    pub hidden: bool,
    /// Entered by hand, and no statement or bank copy has arrived for it yet.
    pub by_hand: bool,
    /// Kept from a partner: with household sync they get the amount, not the details.
    #[serde(default)]
    pub private: bool,
}

#[derive(Debug, Serialize, serde::Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SplitPart {
    pub category: String,
    /// Same sign as the transaction.
    pub cents: i64,
    /// "personal" or "business" for this part; empty or missing follows the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Recategorized {
    pub category: String,
    /// The line moved to the Business side because the category is a business one.
    #[serde(default)]
    pub moved_to_business: bool,
    /// Other transactions that got the category because of the remembered rule.
    pub also_updated: usize,
    /// Hand this back to `undo_category` to put everything as it was.
    pub undo: CategoryUndo,
}

/// What one `set_category` changed, so it can be undone.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CategoryUndo {
    pub id: i64,
    pub previous: Option<String>,
    /// Lines that were uncategorized and got filed by the remembered merchant.
    #[serde(default)]
    pub also: Vec<i64>,
    /// The learned rules before this change; None when nothing was remembered.
    #[serde(default)]
    pub rules_before: Option<Vec<Rule>>,
    /// Set when filing under a business category moved the line to Business: its own side
    /// before ("" = it followed its account), so Undo puts it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side_before: Option<String>,
}

fn split_tags(s: &str) -> Vec<String> {
    s.split(',')
        .map(|t| t.trim().to_lowercase())
        .filter(|t| !t.is_empty())
        .collect()
}

impl App {
    /// Save a note and tags on a transaction. Tags are comma separated; duplicates are dropped.
    pub fn set_note_tags(&mut self, id: i64, note: &str, tags: &str) -> Result<(), String> {
        self.require_edit()?;
        let txn = self.db.get_txn(id).map_err(|e| e.to_string())?;
        self.ensure_open(txn.day)?;
        let mut list = split_tags(tags);
        let mut seen = std::collections::HashSet::new();
        list.retain(|t| seen.insert(t.clone()));
        self.db
            .set_txn_note_tags(id, note.trim(), &list.join(","))
            .map_err(|e| e.to_string())
    }

    /// Split a transaction across categories. The parts must add up exactly to the amount and
    /// carry its sign. An empty list removes the split.
    pub fn set_splits(&mut self, id: i64, parts: Vec<SplitPart>) -> Result<(), String> {
        self.require_edit()?;
        let txn = self.db.get_txn(id).map_err(|e| e.to_string())?;
        self.ensure_open(txn.day)?;
        if !parts.is_empty() {
            if parts.len() < 2 {
                return Err("A split needs at least two parts.".into());
            }
            let amount = txn.amount.cents();
            if parts.iter().any(|p| p.category.trim().is_empty()) {
                return Err("Give every part a category.".into());
            }
            if parts
                .iter()
                .any(|p| p.cents == 0 || (p.cents < 0) != (amount < 0))
            {
                return Err(
                    "Every part must be a non-zero amount in the same direction as the line."
                        .into(),
                );
            }
            let sum: i64 = parts.iter().map(|p| p.cents).sum();
            if sum != amount {
                return Err(format!(
                    "The parts add up to {} cents but the line is {} cents.",
                    sum, amount
                ));
            }
        }
        let summary = |ps: &[(String, i64)]| {
            if ps.is_empty() {
                "not split".to_string()
            } else {
                ps.iter()
                    .map(|(c, cents)| format!("{c} {:.2}", (*cents as f64).abs() / 100.0))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        };
        let old = self.db.splits_of(id).map_err(|e| e.to_string())?;
        let new: Vec<(String, i64)> = parts
            .iter()
            .map(|p| (p.category.trim().to_string(), p.cents))
            .collect();
        if old != new {
            self.db
                .add_history(id, "split", Some(&summary(&old)), Some(&summary(&new)))
                .map_err(|e| e.to_string())?;
        }
        let mut list: Vec<(String, i64, Option<fin_db::sides::Side>)> = vec![];
        for p in parts {
            let side = crate::business::side_filter(p.side.as_deref())?;
            list.push((p.category.trim().to_string(), p.cents, side));
        }
        self.db
            .set_sided_splits(id, &list)
            .map_err(|e| e.to_string())
    }

    pub(crate) fn load_saved_rules(&mut self) {
        if let Ok(Some(json)) = self.db.get_setting(RULES_KEY) {
            if let Ok(saved) = serde_json::from_str::<Vec<Rule>>(&json) {
                self.rules.load_user_rules(saved);
            }
        }
    }

    /// Newest first, at most 500. `only_uncategorized` shows what still needs a category.
    pub fn transactions(
        &self,
        from: &str,
        to: &str,
        only_uncategorized: bool,
    ) -> Result<Vec<TxnRow>, String> {
        self.transactions_limited(from, to, only_uncategorized, Some(MAX_ROWS))
    }

    /// Every line in the range, newest first, with no cap. For totals that must not be cut short.
    pub fn all_transactions(&self, from: &str, to: &str) -> Result<Vec<TxnRow>, String> {
        self.transactions_limited(from, to, false, None)
    }

    fn transactions_limited(
        &self,
        from: &str,
        to: &str,
        only_uncategorized: bool,
        limit: Option<usize>,
    ) -> Result<Vec<TxnRow>, String> {
        let names: HashMap<i64, String> = self
            .db
            .accounts()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(id, n, _, _)| (id.0, n))
            .collect();
        let all_splits = self.db.all_sided_splits().map_err(|e| e.to_string())?;
        let extras = self.db.txn_extras().map_err(|e| e.to_string())?;
        let netted: std::collections::HashSet<i64> = self
            .db
            .netted_ids()
            .map_err(|e| e.to_string())?
            .into_iter()
            .collect();
        let partial: std::collections::HashSet<i64> = self
            .db
            .refund_ids()
            .map_err(|e| e.to_string())?
            .into_iter()
            .collect();
        let account_sides = self.db.account_sides().map_err(|e| e.to_string())?;
        let hand_sides = self.db.txn_sides().map_err(|e| e.to_string())?;
        let side_by = self.db.txn_side_by().map_err(|e| e.to_string())?;
        let owners = self.owners()?;
        let merchants = self.db.txn_merchants().map_err(|e| e.to_string())?;
        let hidden = self.db.hidden_ids().map_err(|e| e.to_string())?;
        let manual: std::collections::HashSet<i64> = self
            .db
            .manual_ids()
            .map_err(|e| e.to_string())?
            .into_iter()
            .collect();
        let hand_owners = self.db.txn_owners().map_err(|e| e.to_string())?;
        let private: std::collections::HashSet<i64> = self
            .db
            .private_txn_ids()
            .map_err(|e| e.to_string())?
            .into_iter()
            .collect();
        let mut rows = self
            .db
            .txns_between(parse_day(from)?, parse_day(to)?)
            .map_err(|e| e.to_string())?;
        rows.sort_by(|a, b| b.day.cmp(&a.day).then(b.id.cmp(&a.id)));
        Ok(rows
            .into_iter()
            .filter(|t| !only_uncategorized || t.category.is_none())
            .take(limit.unwrap_or(usize::MAX))
            .map(|t| {
                let (note, tags) = extras.get(&t.id).cloned().unwrap_or_default();
                let hand = hand_sides.get(&t.id).copied();
                let side = hand
                    .or_else(|| account_sides.get(&t.account.0).copied())
                    .unwrap_or(fin_db::sides::Side::Personal);
                TxnRow {
                    merchant: merchants.get(&t.id).cloned(),
                    hidden: hidden.contains(&t.id),
                    by_hand: manual.contains(&t.id),
                    private: private.contains(&t.id),
                    owner: owners.line(t.id, t.account.0).as_str().to_string(),
                    owner_by_hand: hand_owners.contains_key(&t.id),
                    side: side.as_str().to_string(),
                    side_by_hand: hand.is_some() && !side_by.contains_key(&t.id),
                    refunded: netted.contains(&t.id),
                    partial_refund: partial.contains(&t.id),
                    id: t.id,
                    day: t.day.format("%Y-%m-%d").to_string(),
                    payee: t.payee,
                    memo: t.memo,
                    amount_cents: t.amount.cents(),
                    category: t.category,
                    account: names.get(&t.account.0).cloned().unwrap_or_default(),
                    note,
                    tags: split_tags(&tags),
                    splits: all_splits
                        .get(&t.id)
                        .map(|v| {
                            v.iter()
                                .map(|(c, n, side)| SplitPart {
                                    category: c.clone(),
                                    cents: *n,
                                    side: side.map(|s| s.as_str().to_string()),
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                }
            })
            .collect())
    }

    /// Category names to offer: those in the ledger plus everything the rules can produce.
    pub fn category_choices(&self) -> Result<Vec<String>, String> {
        let mut v = self.db.category_names().map_err(|e| e.to_string())?;
        v.extend(self.rules.category_names());
        // Parents (including starter ones nothing is filed in yet) can be picked too.
        v.extend(self.category_parents().into_values());
        // The Schedule C business categories once "I have a business" is on.
        if self.business_enabled() {
            v.extend(
                crate::business::BUSINESS_STARTERS
                    .iter()
                    .map(|(c, _)| c.to_string()),
            );
            v.push(crate::business::BUSINESS_INCOME.into());
        }
        v.push("Transfer".into());
        v.push("Mortgage".into());
        v.extend(
            crate::categories::STARTER_INCOME
                .iter()
                .map(|s| s.to_string()),
        );
        // Every starter category (paycheck taxes and deductions too), not only the parents,
        // unless the person renamed it.
        let gone = self.renamed_away();
        v.extend(
            crate::categories::DEFAULT_PARENTS
                .iter()
                .map(|(c, _)| c.to_string())
                .filter(|c| !gone.contains(c)),
        );
        let hidden = self.hidden_categories();
        v.retain(|c| !hidden.contains(c));
        v.sort();
        v.dedup();
        // The person's drag-and-drop order first, the rest alphabetically after.
        crate::categories::by_order(&mut v, &self.category_order());
        Ok(v)
    }

    /// Give one transaction a category. With `remember`, also learn the merchant so future
    /// imports and any other uncategorized lines for it are filed the same way.
    /// Add a transaction by hand: cash, or a payment the bank hasn't shown yet. Money out is
    /// negative. When the bank's copy arrives (a statement, a scan or a bank link) it takes this
    /// row over, keeping its category and note, so it is never counted twice. Returns its id.
    pub fn add_transaction(
        &mut self,
        account_id: i64,
        day: &str,
        cents: i64,
        payee: &str,
        category: Option<&str>,
        note: &str,
    ) -> Result<i64, String> {
        self.require_edit()?;
        let day = parse_day(day)?;
        self.ensure_open(day)?;
        let payee = payee.trim();
        if payee.is_empty() {
            return Err("Say who it was paid to or received from.".into());
        }
        if cents == 0 {
            return Err("Enter an amount.".into());
        }
        if cents.abs() > 100_000_000_000 {
            return Err("That amount is too large.".into());
        }
        if !self
            .db
            .accounts()
            .map_err(|e| e.to_string())?
            .iter()
            .any(|a| a.0 .0 == account_id)
        {
            return Err("Choose an account.".into());
        }
        let amount = fin_core::Money::from_cents(cents);
        let category = match category.map(str::trim).filter(|c| !c.is_empty()) {
            Some(c) => Some(c.to_string()),
            None => self.rules.categorize(payee, amount).map(String::from),
        };
        let id = self
            .db
            .add_manual_txn(&fin_db::ledger::NewTxn {
                account: fin_db::ledger::AccountId(account_id),
                day,
                amount,
                payee: payee.to_string(),
                memo: String::new(),
                category,
                stream: None,
            })
            .map_err(|e| e.to_string())?;
        if !note.trim().is_empty() {
            self.db
                .set_txn_note_tags(id, note.trim(), "")
                .map_err(|e| e.to_string())?;
        }
        self.mark_transfers()?;
        self.apply_side_rules()?;
        Ok(id)
    }

    /// Change a transaction entered by hand (account, date, amount, payee), as the side sheet
    /// autosaves it. Lines that came from a statement, a scan or a bank keep the bank's values.
    pub fn update_manual_transaction(
        &mut self,
        id: i64,
        account_id: i64,
        day: &str,
        cents: i64,
        payee: &str,
    ) -> Result<(), String> {
        self.require_edit()?;
        let day = parse_day(day)?;
        self.ensure_open(day)?;
        let payee = payee.trim();
        if payee.is_empty() {
            return Err("Say who it was paid to or received from.".into());
        }
        if cents == 0 {
            return Err("Enter an amount.".into());
        }
        if cents.abs() > 100_000_000_000 {
            return Err("That amount is too large.".into());
        }
        if !self
            .db
            .accounts()
            .map_err(|e| e.to_string())?
            .iter()
            .any(|a| a.0 .0 == account_id)
        {
            return Err("Choose an account.".into());
        }
        if !self.db.is_manual(id).map_err(|e| e.to_string())? {
            return Err("This line came from your bank or a statement, so its amount, date and payee stay as the bank has them.".into());
        }
        let ok = self
            .db
            .update_manual_txn(id, fin_db::ledger::AccountId(account_id), day, cents, payee)
            .map_err(|e| e.to_string())?;
        if !ok {
            return Err("That transaction is gone.".into());
        }
        self.mark_transfers()?;
        self.apply_side_rules()?;
        Ok(())
    }

    pub fn set_category(
        &mut self,
        id: i64,
        category: &str,
        remember: bool,
    ) -> Result<Recategorized, String> {
        self.require_edit()?;
        let category = category.trim();
        if category.is_empty() {
            return Err("Choose or type a category.".into());
        }
        let txn = self.db.get_txn(id).map_err(|e| e.to_string())?;
        self.ensure_open(txn.day)?;
        self.db
            .set_txn_category(id, Some(category))
            .map_err(|e| e.to_string())?;
        let own_side = self
            .db
            .txn_sides()
            .map_err(|e| e.to_string())?
            .get(&id)
            .copied();
        let moved = self.follow_business_category(id, category)?;
        let side_before =
            moved.then(|| own_side.map(|s| s.as_str().to_string()).unwrap_or_default());
        let mut also = 0;
        let mut also_ids = vec![];
        let rules_before = remember.then(|| self.rules.user_rules());
        if remember {
            self.rules.learn(&txn.payee, category);
            let json =
                serde_json::to_string(&self.rules.user_rules()).map_err(|e| e.to_string())?;
            self.db
                .set_setting(RULES_KEY, &json)
                .map_err(|e| e.to_string())?;
            let actor = self.db.history_actor().map_err(|e| e.to_string())?;
            self.db
                .set_history_actor(Some("rule"))
                .map_err(|e| e.to_string())?;
            let filed = self.file_others_by_rule(&mut also, &mut also_ids);
            let _ = self.db.set_history_actor(actor.as_deref());
            filed?;
        }
        Ok(Recategorized {
            category: category.to_string(),
            moved_to_business: moved,
            also_updated: also,
            undo: CategoryUndo {
                id,
                previous: txn.category.clone(),
                also: also_ids,
                rules_before,
                side_before,
            },
        })
    }

    /// Give these lines one category (a merchant or bill picked as a whole), and learn each
    /// merchant so its future lines follow. Lines in a closed month are left as they are.
    /// Returns how many changed.
    pub fn set_lines_category(&mut self, ids: &[i64], category: &str) -> Result<usize, String> {
        self.require_edit()?;
        let category = category.trim();
        if category.is_empty() {
            return Err("Choose or type a category.".into());
        }
        let mut changed = 0;
        let mut payees: Vec<String> = vec![];
        for t in self.db.txns_by_ids(ids).map_err(|e| e.to_string())? {
            if self.is_month_closed(t.day)? {
                continue;
            }
            self.db
                .set_txn_category(t.id, Some(category))
                .map_err(|e| e.to_string())?;
            self.follow_business_category(t.id, category)?;
            changed += 1;
            if !payees.contains(&t.payee) {
                payees.push(t.payee);
            }
        }
        if !payees.is_empty() {
            for p in &payees {
                self.rules.learn(p, category);
            }
            let json =
                serde_json::to_string(&self.rules.user_rules()).map_err(|e| e.to_string())?;
            self.db
                .set_setting(RULES_KEY, &json)
                .map_err(|e| e.to_string())?;
        }
        Ok(changed)
    }

    /// Mortgage payments used to be filed under Housing by the built-in rules. Once, move the
    /// lines a rule would now file under Mortgage there, so the home step and the bills see them.
    pub fn file_mortgages_once(&self) -> Result<(), String> {
        const DONE: &str = "mortgage_category_v1";
        if self
            .db
            .get_setting(DONE)
            .map_err(|e| e.to_string())?
            .is_some()
            || self.require_edit().is_err()
        {
            return Ok(());
        }
        let first = self.db.first_txn_day().map_err(|e| e.to_string())?;
        if let Some(first) = first {
            let last = (self.clock)() + chrono::Duration::days(366);
            for t in self
                .db
                .txns_between(first, last)
                .map_err(|e| e.to_string())?
            {
                if t.category.as_deref() == Some("Housing")
                    && self.rules.categorize(&t.payee, t.amount) == Some("Mortgage")
                    && !self.is_month_closed(t.day)?
                {
                    self.db
                        .set_txn_category(t.id, Some("Mortgage"))
                        .map_err(|e| e.to_string())?;
                }
            }
        }
        self.db.set_setting(DONE, "1").map_err(|e| e.to_string())
    }

    /// File other uncategorized lines by the remembered rules (after learning a merchant).
    fn file_others_by_rule(&self, also: &mut usize, also_ids: &mut Vec<i64>) -> Result<(), String> {
        {
            for other in self.db.uncategorized_txns().map_err(|e| e.to_string())? {
                // A closed month is locked: leave its lines as they are.
                if self.is_month_closed(other.day)? {
                    continue;
                }
                if let Some(c) = self
                    .rules
                    .categorize(&other.payee, other.amount)
                    .map(String::from)
                {
                    self.db
                        .set_txn_category(other.id, Some(&c))
                        .map_err(|e| e.to_string())?;
                    *also += 1;
                    also_ids.push(other.id);
                }
            }
        }
        Ok(())
    }

    /// Put back what one `set_category` changed: the line's old category, the other lines
    /// it filed, and the learned merchant rules. Lines in a month closed since are left.
    pub fn undo_category(&mut self, undo: &CategoryUndo) -> Result<(), String> {
        self.require_edit()?;
        let txn = self.db.get_txn(undo.id).map_err(|e| e.to_string())?;
        self.ensure_open(txn.day)?;
        self.db
            .set_txn_category(undo.id, undo.previous.as_deref())
            .map_err(|e| e.to_string())?;
        if let Some(before) = &undo.side_before {
            let side = crate::business::side_filter(Some(before))?;
            self.db
                .set_txn_side(undo.id, side)
                .map_err(|e| e.to_string())?;
        }
        for &other in &undo.also {
            let Ok(t) = self.db.get_txn(other) else {
                continue;
            };
            if self.is_month_closed(t.day)? {
                continue;
            }
            self.db
                .set_txn_category(other, None)
                .map_err(|e| e.to_string())?;
        }
        if let Some(before) = &undo.rules_before {
            self.rules.set_user_rules(before.clone());
            let json =
                serde_json::to_string(&self.rules.user_rules()).map_err(|e| e.to_string())?;
            self.db
                .set_setting(RULES_KEY, &json)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}
