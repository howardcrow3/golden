//! Ask proposes changes: "tidy up my categories" in Ask returns a batch of rule, category,
//! split and budget changes the person reviews together, approving all or some.
//!
//! Everything here is worked out on this computer from the person's own data. Categories for
//! uncategorized lines come from the local model when one is set up; rules, splits and budgets
//! need no model. Nothing changes until the person approves: each change goes through the
//! proposal queue and the same checks as doing it by hand.

use crate::proposals::{Proposal, ProposedChange};
use crate::App;
use serde::Serialize;
use std::collections::BTreeMap;

/// Most changes in one batch, so it stays reviewable.
pub const MAX_BATCH: usize = 20;
const REASON: &str = "Suggested by Ask";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChangeBatch {
    pub id: String,
    /// One sentence on what was found.
    pub intro: String,
    pub proposals: Vec<Proposal>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BatchOutcome {
    pub approved: usize,
    pub declined: usize,
    /// Approved changes that could no longer be made, with the reason.
    pub failed: Vec<String>,
}

/// Does this question ask Golden to suggest changes (rather than ask about numbers)?
pub fn asks_for_changes(q: &str) -> bool {
    let q = q.to_lowercase();
    let verb = [
        "tidy",
        "clean up",
        "cleanup",
        "organize",
        "organise",
        "sort out",
        "fix my",
        "suggest",
        "propose",
        "set up my",
        "improve my",
    ]
    .iter()
    .any(|v| q.contains(v));
    let thing = ["categor", "rule", "budget", "split", "transaction"]
        .iter()
        .any(|t| q.contains(t));
    verb && thing
}

impl App {
    /// Work out a batch of changes for the person to review. Earlier Ask batches still waiting
    /// are set aside first, so only one is open at a time. None when nothing is worth changing.
    pub fn ask_for_changes(&mut self, question: &str) -> Result<Option<ChangeBatch>, String> {
        self.require_edit()?;
        let q = question.to_lowercase();
        let all = !["categor", "rule", "budget", "split"]
            .iter()
            .any(|t| q.contains(t));
        let want = |t: &str| all || q.contains(t);
        for p in self.pending_proposals()? {
            if p.batch.is_some() {
                self.decline_proposal(&p.id)?;
            }
        }
        let mut changes: Vec<ProposedChange> = vec![];
        if want("rule") || want("categor") {
            changes.extend(self.rule_changes()?);
        }
        if want("split") {
            changes.extend(self.split_changes()?);
        }
        if want("categor") {
            changes.extend(self.category_changes());
        }
        if want("budget") {
            changes.extend(self.budget_changes()?);
        }
        changes.truncate(MAX_BATCH);
        if changes.is_empty() {
            return Ok(None);
        }
        let id = format!("ask-{}", (self.clock)().format("%Y%m%d"))
            + &format!("-{}", self.proposals()?.len());
        let mut proposals = vec![];
        for c in changes {
            // A change that no longer checks out (a line deleted meanwhile) is just left out.
            if let Ok(p) = self.store_proposal(c, REASON, Some(&id)) {
                proposals.push(p);
            }
        }
        if proposals.is_empty() {
            return Ok(None);
        }
        let n = proposals.len();
        Ok(Some(ChangeBatch {
            intro: format!(
                "I found {n} change{} you might want. Nothing changes until you approve.",
                if n == 1 { "" } else { "s" }
            ),
            id,
            proposals,
        }))
    }

    /// Approve the chosen changes of a batch and decline the rest.
    pub fn decide_batch(
        &mut self,
        batch: &str,
        approve: &[String],
    ) -> Result<BatchOutcome, String> {
        let waiting: Vec<Proposal> = self
            .pending_proposals()?
            .into_iter()
            .filter(|p| p.batch.as_deref() == Some(batch))
            .collect();
        if waiting.is_empty() {
            return Err("Those suggestions were already decided.".into());
        }
        let mut out = BatchOutcome {
            approved: 0,
            declined: 0,
            failed: vec![],
        };
        // Oldest first, so a remembered rule is learned before the lines it would file.
        for p in waiting.into_iter().rev() {
            if approve.contains(&p.id) {
                match self.approve_proposal(&p.id) {
                    Ok(_) => out.approved += 1,
                    Err(e) => out.failed.push(format!("{}: {e}", p.summary)),
                }
            } else {
                self.decline_proposal(&p.id)?;
                out.declined += 1;
            }
        }
        Ok(out)
    }

    /// Merchants filed by hand the same way at least twice that no rule files yet.
    fn rule_changes(&self) -> Result<Vec<ProposedChange>, String> {
        let today = (self.clock)().format("%Y-%m-%d").to_string();
        let rows = self.transactions("2000-01-01", &today, false)?;
        let mut by_merchant: BTreeMap<String, Vec<&crate::transactions::TxnRow>> = BTreeMap::new();
        for r in &rows {
            if r.category.is_some() && r.splits.is_empty() {
                by_merchant
                    .entry(fin_ledger::normalize::merchant_key(&r.payee))
                    .or_default()
                    .push(r);
            }
        }
        let mut out = vec![];
        for (key, lines) in by_merchant {
            if key.is_empty() || lines.len() < 2 {
                continue;
            }
            let cat = lines[0].category.clone().unwrap_or_default();
            if cat == crate::transfers::CATEGORY
                || lines
                    .iter()
                    .any(|l| l.category.as_deref() != Some(cat.as_str()))
            {
                continue;
            }
            let newest = lines[0];
            let amount = fin_core::Money::from_cents(newest.amount_cents);
            if self.rules.categorize(&newest.payee, amount) == Some(cat.as_str()) {
                continue;
            }
            out.push(ProposedChange::Rule {
                txn_id: newest.id,
                category: cat,
            });
        }
        Ok(out)
    }

    /// Lines from a merchant the person has split by hand before (without saving the split
    /// for the merchant), split the same way.
    fn split_changes(&self) -> Result<Vec<ProposedChange>, String> {
        let saved = self.split_rules();
        let today = (self.clock)().format("%Y-%m-%d").to_string();
        let rows = self.transactions("2000-01-01", &today, false)?;
        // Newest split per merchant, as shares of the amount.
        let mut shares: BTreeMap<String, Vec<crate::split_rules::SplitShare>> = BTreeMap::new();
        for r in &rows {
            if r.splits.len() < 2 || r.amount_cents == 0 {
                continue;
            }
            let key = fin_ledger::normalize::merchant_key(&r.payee);
            if key.is_empty()
                || shares.contains_key(&key)
                || saved.keys().any(|k| key.contains(k.as_str()))
            {
                continue;
            }
            let mut list: Vec<crate::split_rules::SplitShare> = r
                .splits
                .iter()
                .map(|p| crate::split_rules::SplitShare {
                    category: p.category.clone(),
                    basis_points: p.cents * 10_000 / r.amount_cents,
                    side: p.side.clone(),
                })
                .collect();
            let used: i64 = list.iter().map(|s| s.basis_points).sum();
            if let Some(last) = list.last_mut() {
                last.basis_points += 10_000 - used;
            }
            shares.insert(key, list);
        }
        let mut out = vec![];
        for r in &rows {
            if !r.splits.is_empty() || r.category.as_deref() == Some(crate::transfers::CATEGORY) {
                continue;
            }
            let key = fin_ledger::normalize::merchant_key(&r.payee);
            let Some(s) = shares.get(&key) else {
                continue;
            };
            if let Some(parts) = crate::split_rules::parts_for(r.amount_cents, s) {
                out.push(ProposedChange::Split {
                    txn_id: r.id,
                    parts,
                });
            }
        }
        Ok(out)
    }

    /// Categories for uncategorized lines, from the local model when one is set up.
    fn category_changes(&self) -> Vec<ProposedChange> {
        self.suggest_categories()
            .unwrap_or_default()
            .into_iter()
            .map(|s| ProposedChange::Category {
                txn_id: s.id,
                category: s.category,
                remember: false,
            })
            .collect()
    }

    /// Budgets for categories with steady spending and no budget yet: the 6-month average.
    fn budget_changes(&self) -> Result<Vec<ProposedChange>, String> {
        let day = (self.clock)().format("%Y-%m-%d").to_string();
        let fill = self.budget_fill(&day, 6, None)?;
        Ok(fill
            .rows
            .into_iter()
            .filter(|r| {
                r.current_cents.is_none() && r.months_with_spending >= 3 && r.average_cents > 0
            })
            .map(|r| ProposedChange::Budget {
                category: r.category,
                monthly_cents: r.average_cents,
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::asks_for_changes;

    #[test]
    fn tells_change_requests_from_questions() {
        assert!(asks_for_changes("Tidy up my categories"));
        assert!(asks_for_changes("suggest budgets for me"));
        assert!(asks_for_changes("Can you clean up my transactions?"));
        assert!(!asks_for_changes("How much did I spend on groceries?"));
        assert!(!asks_for_changes("suggest a vacation spot"));
    }
}
