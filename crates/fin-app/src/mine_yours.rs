//! Mine, yours and ours for a couple: each partner's and the joint income, spending and
//! balances over a range, and budgets each partner keeps for their own spending. Every line
//! still counts once, so the owners' figures add up to the household's.
use crate::App;
use chrono::{Datelike, NaiveDate};
use serde::Serialize;
use std::collections::BTreeMap;

const KEY: &str = "budgets.owners";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnerSplit {
    /// A person id, or "joint".
    pub id: String,
    pub label: String,
    pub income_cents: i64,
    /// Spending as a positive amount (refunds lower it).
    pub spending_cents: i64,
    pub holds_cents: i64,
    pub owes_cents: i64,
    pub by_category: BTreeMap<String, i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnerBudget {
    pub category: String,
    /// The monthly amount times the months in the range.
    pub budget_cents: i64,
    pub monthly_cents: i64,
    pub spent_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnerView {
    #[serde(flatten)]
    pub split: OwnerSplit,
    pub budgets: Vec<OwnerBudget>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MineYoursOurs {
    pub from: String,
    pub to: String,
    pub months: i64,
    pub owners: Vec<OwnerView>,
}

/// Calendar months touched by the range (at least one).
pub fn months_in(from: NaiveDate, to: NaiveDate) -> i64 {
    let a = from.year() as i64 * 12 + from.month0() as i64;
    let b = to.year() as i64 * 12 + to.month0() as i64;
    (b - a + 1).max(1)
}

impl App {
    fn owner_budget_map(&self) -> Result<BTreeMap<String, BTreeMap<String, i64>>, String> {
        Ok(self
            .db
            .get_setting(KEY)
            .map_err(|e| e.to_string())?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default())
    }

    /// Each owner's figures between `from` and `to` (YYYY-MM-DD), people first, then joint.
    pub fn mine_yours_ours(&self, from: &str, to: &str) -> Result<MineYoursOurs, String> {
        let prep = self.prepare_workbook(from, to)?;
        let (f, t) = prep.range();
        let months = months_in(f, t);
        let budgets = self.owner_budget_map()?;
        let owners = prep
            .owner_split()
            .into_iter()
            .map(|split| {
                let mine = budgets.get(&split.id).cloned().unwrap_or_default();
                let budgets = mine
                    .into_iter()
                    .map(|(category, monthly)| OwnerBudget {
                        spent_cents: split.by_category.get(&category).copied().unwrap_or(0),
                        budget_cents: monthly * months,
                        monthly_cents: monthly,
                        category,
                    })
                    .collect();
                OwnerView { split, budgets }
            })
            .collect();
        Ok(MineYoursOurs {
            from: f.format("%Y-%m-%d").to_string(),
            to: t.format("%Y-%m-%d").to_string(),
            months,
            owners,
        })
    }

    /// Set (or with None, remove) one partner's own monthly budget for a category.
    pub fn set_owner_budget(
        &self,
        owner: &str,
        category: &str,
        monthly_cents: Option<i64>,
    ) -> Result<(), String> {
        self.require_edit()?;
        let category = category.trim();
        if category.is_empty() {
            return Err("Choose a category.".into());
        }
        if !self.owner_choices()?.iter().any(|o| o.id == owner) {
            return Err("Choose someone in the household.".into());
        }
        if monthly_cents.is_some_and(|c| c < 0) {
            return Err("A budget can't be negative.".into());
        }
        let mut all = self.owner_budget_map()?;
        let mine = all.entry(owner.to_string()).or_default();
        match monthly_cents {
            Some(c) => {
                mine.insert(category.to_string(), c);
            }
            None => {
                mine.remove(category);
            }
        }
        all.retain(|_, m| !m.is_empty());
        self.db
            .set_setting(
                KEY,
                &serde_json::to_string(&all).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_are_calendar_months_touched() {
        let d = |s| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        assert_eq!(months_in(d("2026-11-01"), d("2026-11-30")), 1);
        assert_eq!(months_in(d("2026-11-15"), d("2027-01-02")), 3);
        assert_eq!(months_in(d("2026-11-15"), d("2026-11-01")), 1);
    }
}
