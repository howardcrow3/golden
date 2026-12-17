//! Spending budgets: a monthly amount per category (and an optional overall one),
//! shown against what was actually spent in any week, month, quarter or year.
use crate::{grain_of, App};
use fin_db::ledger::Metric;
use fin_db::sides::Side;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const KEY: &str = "budgets";
/// The business's own budgets, used once "I have a business" is on.
pub const BUSINESS_KEY: &str = "budgets.business";
/// Key of the overall budget.
pub const TOTAL: &str = "*";

/// Monthly budget in cents by category; `TOTAL` is the overall one.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Budgets {
    pub monthly: BTreeMap<String, i64>,
    /// Categories whose unspent (or overspent) money carries into the next month.
    #[serde(default)]
    pub rollover: std::collections::BTreeSet<String>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BudgetRow {
    /// Category name, or "Total".
    pub category: String,
    pub budget_cents: i64,
    pub spent_cents: i64,
    /// Budget plus rollover minus spent; negative means over budget.
    pub remaining_cents: i64,
    /// Carried in from earlier months (monthly view, for categories set to roll over).
    pub rollover_cents: i64,
    /// Whether this category rolls over month to month.
    pub rolls: bool,
}

/// How far back rollover looks.
const ROLLOVER_MONTHS: usize = 12;

/// A monthly amount expressed per `grain` by average length in days; mirrors the UI's
/// `convertBudget` (units are 1/4800ths of a day).
pub fn convert_monthly(cents: i64, grain: &str) -> Result<i64, String> {
    let unit: i128 = match grain {
        "week" => 33_600,
        "month" => 146_097,
        "quarter" => 438_291,
        "year" => 1_753_164,
        other => return Err(format!("unknown grain {other:?}")),
    };
    let n = cents as i128 * unit;
    let d: i128 = 146_097;
    Ok(((n * 2 + d) / (2 * d)) as i64)
}

impl App {
    pub fn budgets(&self) -> Result<Budgets, String> {
        self.side_budgets(None)
    }

    /// The setting a side's budgets live in, and the side whose spending they're measured
    /// against. Business budgets are kept apart so the business can have its own limits; with
    /// the switch off, or for All, it is the household's budgets against all spending.
    fn budget_scope(&self, side: Option<&str>) -> Result<(&'static str, Option<Side>), String> {
        let side = crate::business::side_filter(side)?;
        if !self.business_enabled() {
            return Ok((KEY, None));
        }
        Ok(match side {
            Some(Side::Business) => (BUSINESS_KEY, Some(Side::Business)),
            Some(Side::Personal) => (KEY, Some(Side::Personal)),
            None => (KEY, None),
        })
    }

    pub(crate) fn budget_scope_pub(
        &self,
        side: Option<&str>,
    ) -> Result<(&'static str, Option<Side>), String> {
        self.budget_scope(side)
    }

    /// Budgets for a side ("personal", "business", or None / "all").
    pub fn side_budgets(&self, side: Option<&str>) -> Result<Budgets, String> {
        let (key, _) = self.budget_scope(side)?;
        match self.db.get_setting(key).map_err(|e| e.to_string())? {
            Some(s) => {
                serde_json::from_str(&s).map_err(|e| format!("saved budgets are unreadable: {e}"))
            }
            None => Ok(Budgets::default()),
        }
    }

    /// Set a category's monthly budget; zero removes it. Use `TOTAL` for the overall budget.
    pub fn set_budget(&self, category: &str, monthly_cents: i64) -> Result<Budgets, String> {
        self.set_side_budget(category, monthly_cents, None)
    }

    pub fn set_side_budget(
        &self,
        category: &str,
        monthly_cents: i64,
        side: Option<&str>,
    ) -> Result<Budgets, String> {
        self.require_edit()?;
        let (key, _) = self.budget_scope(side)?;
        let category = category.trim();
        if category.is_empty() {
            return Err("choose a category for the budget".into());
        }
        if monthly_cents < 0 {
            return Err("a budget can't be negative".into());
        }
        let mut b = self.side_budgets(side)?;
        if monthly_cents == 0 {
            b.monthly.remove(category);
        } else {
            b.monthly.insert(category.to_string(), monthly_cents);
        }
        let json = serde_json::to_string(&b).map_err(|e| e.to_string())?;
        self.db.set_setting(key, &json).map_err(|e| e.to_string())?;
        Ok(b)
    }

    /// Turn rollover on or off for a category (or the overall budget).
    pub fn set_rollover(&self, category: &str, on: bool) -> Result<Budgets, String> {
        self.set_side_rollover(category, on, None)
    }

    pub fn set_side_rollover(
        &self,
        category: &str,
        on: bool,
        side: Option<&str>,
    ) -> Result<Budgets, String> {
        self.require_edit()?;
        let (key, _) = self.budget_scope(side)?;
        let category = category.trim();
        let mut b = self.side_budgets(side)?;
        if !b.monthly.contains_key(category) {
            return Err("Set a budget for that category first.".into());
        }
        if on {
            b.rollover.insert(category.to_string());
        } else {
            b.rollover.remove(category);
        }
        let json = serde_json::to_string(&b).map_err(|e| e.to_string())?;
        self.db.set_setting(key, &json).map_err(|e| e.to_string())?;
        Ok(b)
    }

    /// Spending by category for a period, with each parent's subcategories added into it, so
    /// a budget on a parent covers everything filed under it.
    pub(crate) fn rolled_spending(
        &self,
        p: fin_core::PeriodKey,
        side: Option<Side>,
    ) -> Result<BTreeMap<String, i64>, String> {
        let raw: BTreeMap<String, i64> = self
            .db
            .side_category_totals(p, Metric::Spending, side)
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(c, m)| (c, m.cents()))
            .collect();
        Ok(crate::categories::roll_up(&raw, &self.category_parents()))
    }

    /// Sum of rolled-up totals over top-level categories only: each dollar once.
    pub(crate) fn top_level_sum(&self, rolled: &BTreeMap<String, i64>) -> i64 {
        let parents = self.category_parents();
        rolled
            .iter()
            .filter(|(c, _)| !parents.contains_key(*c))
            .map(|(_, v)| v)
            .sum()
    }

    /// Budget minus spending summed over the months before `p`, back to the first transaction
    /// (at most a year). Only the monthly view rolls over.
    fn rollover_into(
        &self,
        p: fin_core::PeriodKey,
        b: &Budgets,
        side: Option<Side>,
    ) -> Result<BTreeMap<String, i64>, String> {
        let mut carry: BTreeMap<String, i64> = BTreeMap::new();
        if p.grain != fin_core::Grain::Month || b.rollover.is_empty() {
            return Ok(carry);
        }
        let first = match self.db.first_txn_day().map_err(|e| e.to_string())? {
            Some(d) => fin_core::PeriodKey::containing(fin_core::Grain::Month, d),
            None => return Ok(carry),
        };
        let mut q = p.prev();
        for _ in 0..ROLLOVER_MONTHS {
            if q.start < first.start {
                break;
            }
            let spent = self.rolled_spending(q, side)?;
            for cat in &b.rollover {
                let Some(monthly) = b.monthly.get(cat) else {
                    continue;
                };
                let s = if cat == TOTAL {
                    self.top_level_sum(&spent)
                } else {
                    spent.get(cat).copied().unwrap_or(0)
                };
                *carry.entry(cat.clone()).or_insert(0) += monthly - s;
            }
            q = q.prev();
        }
        Ok(carry)
    }

    /// Budget against spending for the period containing `day`. The overall row comes first
    /// when set; categories follow, most overspent first.
    pub fn budget_status(&self, day: &str, grain: &str) -> Result<Vec<BudgetRow>, String> {
        self.side_budget_status(day, grain, None)
    }

    /// As `budget_status`, for one side's budgets against that side's spending.
    pub fn side_budget_status(
        &self,
        day: &str,
        grain: &str,
        side: Option<&str>,
    ) -> Result<Vec<BudgetRow>, String> {
        let g = grain_of(grain)?;
        let p = fin_core::PeriodKey::containing(g, crate::parse_day(day)?);
        let (_, spend_side) = self.budget_scope(side)?;
        let spent = self.rolled_spending(p, spend_side)?;
        let b = self.side_budgets(side)?;
        let carry = self.rollover_into(p, &b, spend_side)?;
        let mut rows = vec![];
        for (cat, monthly) in &b.monthly {
            if cat == TOTAL {
                continue;
            }
            let budget = convert_monthly(*monthly, grain)?;
            let s = spent.get(cat).copied().unwrap_or(0);
            let r = carry.get(cat).copied().unwrap_or(0);
            rows.push(BudgetRow {
                category: cat.clone(),
                budget_cents: budget,
                spent_cents: s,
                remaining_cents: budget + r - s,
                rollover_cents: r,
                rolls: b.rollover.contains(cat),
            });
        }
        rows.sort_by_key(|r| (r.remaining_cents, r.category.clone()));
        if let Some(t) = b.monthly.get(TOTAL) {
            let budget = convert_monthly(*t, grain)?;
            let s: i64 = self.top_level_sum(&spent);
            let r = carry.get(TOTAL).copied().unwrap_or(0);
            rows.insert(
                0,
                BudgetRow {
                    category: "Total".into(),
                    budget_cents: budget,
                    spent_cents: s,
                    remaining_cents: budget + r - s,
                    rollover_cents: r,
                    rolls: b.rollover.contains(TOTAL),
                },
            );
        }
        Ok(rows)
    }
}
