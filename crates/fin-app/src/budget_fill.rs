//! Budget fill: start budgets from what was really spent. For each category, the average
//! monthly spending over the last few whole months (6 by default), with last month beside it,
//! so a budget can be set for every category in one step instead of typed one by one.
//!
//! Only whole months count: the current month is left out, and so is a first month that the
//! imported history only partly covers, so a short history doesn't drag averages down.
//! Spending is what the totals already count, so transfers, refunds, hidden lines and split
//! parts are handled once, the same way as everywhere else.
use crate::budget::{Budgets, TOTAL};
use crate::App;
use chrono::Datelike;
use fin_core::{Grain, PeriodKey};
use fin_db::ledger::Metric;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A first month whose history starts after this day of the month is only partly covered.
const PARTIAL_AFTER_DAY: u32 = 7;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BudgetFillRow {
    pub category: String,
    /// Average monthly spending over the months counted, rounded up to a whole dollar.
    pub average_cents: i64,
    /// Spending in the last whole month.
    pub last_month_cents: i64,
    /// Months (of those counted) with any spending in this category.
    pub months_with_spending: usize,
    /// The budget set now, if any.
    pub current_cents: Option<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BudgetFill {
    /// Whole months averaged ("2026-05" to "2026-10"); 0 when there is no whole month yet.
    pub months: usize,
    pub from_month: Option<String>,
    pub to_month: Option<String>,
    /// Biggest average first.
    pub rows: Vec<BudgetFillRow>,
    /// Sum of the rows' averages.
    pub total_average_cents: i64,
}

/// One budget to set from a fill.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BudgetPick {
    pub category: String,
    pub monthly_cents: i64,
}

fn round_up_dollar(cents: i64) -> i64 {
    (cents + 99).div_euclid(100) * 100
}

impl App {
    /// Average monthly spending by category over the last `months` whole months before the
    /// month containing `day` (1 to 24).
    pub fn budget_fill(
        &self,
        day: &str,
        months: u32,
        side: Option<&str>,
    ) -> Result<BudgetFill, String> {
        if !(1..=24).contains(&months) {
            return Err("Average over 1 to 24 months.".into());
        }
        let today = crate::parse_day(day)?;
        let (_, spend_side) = self.budget_scope_pub(side)?;
        let current = self.side_budgets(side)?;
        let Some(first_day) = self.db.first_txn_day().map_err(|e| e.to_string())? else {
            return Ok(empty());
        };
        let mut first = PeriodKey::containing(Grain::Month, first_day);
        if first_day.day() > PARTIAL_AFTER_DAY {
            first = first.next();
        }
        let last = PeriodKey::containing(Grain::Month, today).prev();
        let mut counted = vec![];
        let mut p = last;
        while counted.len() < months as usize && p.start >= first.start {
            counted.push(p);
            p = p.prev();
        }
        if counted.is_empty() {
            return Ok(empty());
        }
        let mut sums: BTreeMap<String, (i64, i64, usize)> = BTreeMap::new();
        for (i, p) in counted.iter().enumerate() {
            for (cat, m) in self
                .db
                .side_category_totals(*p, Metric::Spending, spend_side)
                .map_err(|e| e.to_string())?
            {
                let c = m.cents();
                if cat == "Uncategorized" || c <= 0 {
                    continue;
                }
                let e = sums.entry(cat).or_default();
                e.0 += c;
                if i == 0 {
                    e.1 = c;
                }
                e.2 += 1;
            }
        }
        let n = counted.len() as i64;
        let mut rows: Vec<BudgetFillRow> = sums
            .into_iter()
            .map(|(category, (sum, last, with))| BudgetFillRow {
                average_cents: round_up_dollar((sum + n - 1) / n),
                last_month_cents: last,
                months_with_spending: with,
                current_cents: current.monthly.get(&category).copied(),
                category,
            })
            .collect();
        rows.sort_by(|a, b| {
            b.average_cents
                .cmp(&a.average_cents)
                .then(a.category.cmp(&b.category))
        });
        Ok(BudgetFill {
            months: counted.len(),
            from_month: counted.last().map(|p| p.to_string()),
            to_month: counted.first().map(|p| p.to_string()),
            total_average_cents: rows.iter().map(|r| r.average_cents).sum(),
            rows,
        })
    }

    /// Set several budgets at once (a zero removes one). With `total`, the overall budget
    /// becomes the sum of every category budget afterwards.
    pub fn apply_budget_fill(
        &self,
        picks: &[BudgetPick],
        total: bool,
        side: Option<&str>,
    ) -> Result<Budgets, String> {
        self.require_edit()?;
        if picks.iter().any(|p| p.monthly_cents < 0) {
            return Err("a budget can't be negative".into());
        }
        if picks
            .iter()
            .any(|p| p.category.trim().is_empty() || p.category.trim() == TOTAL)
        {
            return Err("choose a category for each budget".into());
        }
        let mut b = self.side_budgets(side)?;
        for p in picks {
            self.set_side_budget(&p.category, p.monthly_cents, side)?;
        }
        if total {
            b = self.side_budgets(side)?;
            let sum: i64 = b
                .monthly
                .iter()
                .filter(|(c, _)| c.as_str() != TOTAL)
                .map(|(_, v)| *v)
                .sum();
            b = self.set_side_budget(TOTAL, sum, side)?;
        } else if !picks.is_empty() {
            b = self.side_budgets(side)?;
        }
        Ok(b)
    }
}

fn empty() -> BudgetFill {
    BudgetFill {
        months: 0,
        from_month: None,
        to_month: None,
        rows: vec![],
        total_average_cents: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::round_up_dollar;

    #[test]
    fn rounds_up_to_whole_dollars() {
        assert_eq!(round_up_dollar(0), 0);
        assert_eq!(round_up_dollar(1), 100);
        assert_eq!(round_up_dollar(10_000), 10_000);
        assert_eq!(round_up_dollar(10_001), 10_100);
    }
}
