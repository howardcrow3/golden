//! Fixed, flexible and non-monthly budgets: an optional view on top of category budgets.
//!
//! Each budgeted category falls in one group. Golden guesses from the last 12 whole months:
//! spending in fewer than half of them is non-monthly (insurance, gifts, car registration),
//! about the same amount every month is fixed (rent, phone), and the rest is flexible. The
//! person can move any category; their choice is kept. Non-monthly categories are also shown
//! for the year so far, since a month on its own says little about them.
use crate::budget::{convert_monthly, TOTAL};
use crate::App;
use chrono::Datelike;
use fin_core::{Grain, PeriodKey};
use fin_db::ledger::Metric;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const KINDS_KEY: &str = "budget.kinds";
const LOOK_BACK: usize = 12;
/// Fewer months of history than this and everything is flexible.
const MIN_MONTHS: usize = 3;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum BudgetKind {
    Fixed,
    Flexible,
    NonMonthly,
}

impl BudgetKind {
    pub fn label(self) -> &'static str {
        match self {
            BudgetKind::Fixed => "Fixed",
            BudgetKind::Flexible => "Flexible",
            BudgetKind::NonMonthly => "Non-monthly",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s {
            "fixed" => Some(BudgetKind::Fixed),
            "flexible" => Some(BudgetKind::Flexible),
            "nonMonthly" | "non_monthly" | "nonmonthly" => Some(BudgetKind::NonMonthly),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GroupRow {
    pub category: String,
    pub kind: BudgetKind,
    /// True when Golden guessed the group; false when the person chose it.
    pub guessed: bool,
    pub budget_cents: i64,
    pub spent_cents: i64,
    pub remaining_cents: i64,
    /// Year so far (non-monthly rows): the budget for the months so far and what was spent.
    pub year_budget_cents: i64,
    pub year_spent_cents: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BudgetGroup {
    pub kind: BudgetKind,
    pub label: String,
    pub budget_cents: i64,
    pub spent_cents: i64,
    pub remaining_cents: i64,
    pub rows: Vec<GroupRow>,
}

/// Guess a category's group from its monthly spending (oldest first, whole months only).
pub fn guess_kind(monthly: &[i64]) -> BudgetKind {
    if monthly.len() < MIN_MONTHS {
        return BudgetKind::Flexible;
    }
    let with: Vec<i64> = monthly.iter().copied().filter(|&c| c > 0).collect();
    if with.len() * 2 < monthly.len() {
        return BudgetKind::NonMonthly;
    }
    if with.len() == monthly.len() {
        let max = *with.iter().max().unwrap_or(&0);
        let min = *with.iter().min().unwrap_or(&0);
        let mean = with.iter().sum::<i64>() / with.len() as i64;
        // Within 5% of the average either way, or a couple of dollars on small bills.
        if max - min <= (mean / 10).max(200) {
            return BudgetKind::Fixed;
        }
    }
    BudgetKind::Flexible
}

impl App {
    pub(crate) fn budget_kinds_pub(&self) -> Result<BTreeMap<String, BudgetKind>, String> {
        self.budget_kinds()
    }

    fn budget_kinds(&self) -> Result<BTreeMap<String, BudgetKind>, String> {
        let Some(json) = self.db.get_setting(KINDS_KEY).map_err(|e| e.to_string())? else {
            return Ok(BTreeMap::new());
        };
        Ok(serde_json::from_str(&json).unwrap_or_default())
    }

    /// Put a category in a group ("fixed", "flexible", "nonMonthly"), or "" to let Golden guess.
    pub fn set_budget_kind(&mut self, category: &str, kind: &str) -> Result<(), String> {
        self.require_edit()?;
        let category = category.trim();
        if category.is_empty() {
            return Err("Choose a category.".into());
        }
        let mut kinds = self.budget_kinds()?;
        if kind.trim().is_empty() {
            kinds.remove(category);
        } else {
            let k =
                BudgetKind::parse(kind.trim()).ok_or_else(|| format!("Unknown group {kind:?}."))?;
            kinds.insert(category.to_string(), k);
        }
        let json = serde_json::to_string(&kinds).map_err(|e| e.to_string())?;
        self.db
            .set_setting(KINDS_KEY, &json)
            .map_err(|e| e.to_string())
    }

    /// This month's budgets grouped as fixed, flexible and non-monthly (groups with no
    /// budgeted category are left out).
    pub fn budget_groups(&self, day: &str, side: Option<&str>) -> Result<Vec<BudgetGroup>, String> {
        let today = crate::parse_day(day)?;
        let (_, spend_side) = self.budget_scope_pub(side)?;
        let budgets = self.side_budgets(side)?;
        let chosen = self.budget_kinds()?;
        let this_month = PeriodKey::containing(Grain::Month, today);
        let spent_in = |p: PeriodKey| -> Result<BTreeMap<String, i64>, String> {
            Ok(self
                .db
                .side_category_totals(p, Metric::Spending, spend_side)
                .map_err(|e| e.to_string())?
                .into_iter()
                .map(|(c, m)| (c, m.cents()))
                .collect())
        };
        // Whole months before this one, back to the first month with history.
        let first = self.db.first_txn_day().map_err(|e| e.to_string())?;
        let mut past: Vec<BTreeMap<String, i64>> = vec![];
        if let Some(first_day) = first {
            let mut start = PeriodKey::containing(Grain::Month, first_day);
            if first_day.day() > 7 {
                start = start.next();
            }
            let mut p = this_month.prev();
            while past.len() < LOOK_BACK && p.start >= start.start {
                past.push(spent_in(p)?);
                p = p.prev();
            }
            past.reverse();
        }
        let now = spent_in(this_month)?;
        // Year so far, this month included.
        let mut year: BTreeMap<String, i64> = BTreeMap::new();
        let mut months_this_year = 0;
        let mut p = PeriodKey::containing(
            Grain::Month,
            today
                .with_month(1)
                .unwrap_or(today)
                .with_day(1)
                .unwrap_or(today),
        );
        while p.start <= this_month.start {
            for (c, v) in spent_in(p)? {
                *year.entry(c).or_default() += v;
            }
            months_this_year += 1;
            p = p.next();
        }
        let mut groups: BTreeMap<BudgetKind, Vec<GroupRow>> = BTreeMap::new();
        for (cat, monthly) in &budgets.monthly {
            if cat == TOTAL {
                continue;
            }
            let (kind, guessed) = match chosen.get(cat) {
                Some(k) => (*k, false),
                None => {
                    let hist: Vec<i64> = past
                        .iter()
                        .map(|m| m.get(cat).copied().unwrap_or(0))
                        .collect();
                    (guess_kind(&hist), true)
                }
            };
            let budget = convert_monthly(*monthly, "month")?;
            let spent = now.get(cat).copied().unwrap_or(0);
            groups.entry(kind).or_default().push(GroupRow {
                category: cat.clone(),
                kind,
                guessed,
                budget_cents: budget,
                spent_cents: spent,
                remaining_cents: budget - spent,
                year_budget_cents: budget * months_this_year,
                year_spent_cents: year.get(cat).copied().unwrap_or(0),
            });
        }
        Ok(groups
            .into_iter()
            .map(|(kind, mut rows)| {
                rows.sort_by(|a, b| a.category.cmp(&b.category));
                let budget_cents = rows.iter().map(|r| r.budget_cents).sum();
                let spent_cents = rows.iter().map(|r| r.spent_cents).sum();
                BudgetGroup {
                    kind,
                    label: kind.label().into(),
                    budget_cents,
                    spent_cents,
                    remaining_cents: budget_cents - spent_cents,
                    rows,
                }
            })
            .collect())
    }
}
