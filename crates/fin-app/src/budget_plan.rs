//! The budget grid: income and spending by category, month by month or year by year, with what
//! actually happened in past months and what is planned for the months ahead.
//!
//! A planned amount for a month comes from, in order: an amount set for that month, the
//! category's monthly budget (or planned monthly income), then the recurring bills and paychecks
//! Golden has found in that category. Categories with money in the shown periods but nothing
//! planned are "unbudgeted", so the screen can fold them away.
use crate::budget::TOTAL;
use crate::budget_groups::{guess_kind, BudgetKind};
use crate::App;
use chrono::{Datelike, Duration};
use fin_core::{Grain, NaiveDate, PeriodKey};
use fin_db::ledger::Metric;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const PLAN_KEY: &str = "budget.plan";
pub const BUSINESS_PLAN_KEY: &str = "budget.plan.business";
/// Most periods one grid may show (ten years of months).
const MAX_PERIODS: usize = 120;
const LOOK_BACK: usize = 12;

/// Amounts set for single months, and planned monthly income by category.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct BudgetPlan {
    /// category -> "YYYY-MM" -> cents. Spending and income categories share it.
    #[serde(default)]
    pub months: BTreeMap<String, BTreeMap<String, i64>>,
    /// Planned income per month by income category.
    #[serde(default)]
    pub income: BTreeMap<String, i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GridCell {
    /// What came in or went out (always positive for the row's own direction).
    pub actual_cents: i64,
    pub planned_cents: i64,
    /// "set" (typed for this month), "budget", "recurring", "mixed" (a year of several) or "".
    pub source: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GridRow {
    pub category: String,
    /// "income", "fixed", "flexible" or "nonMonthly".
    pub group: String,
    /// Day of the month a monthly bill or paycheck usually lands, when Golden found one.
    pub due_day: Option<u32>,
    /// False when nothing is planned in any shown period.
    pub budgeted: bool,
    pub cells: Vec<GridCell>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BudgetGrid {
    /// "month" or "year".
    pub grain: String,
    /// Period keys: "2026-03" or "2026".
    pub periods: Vec<String>,
    /// Index of the period holding today, or -1 when today is not shown.
    pub current: i64,
    pub rows: Vec<GridRow>,
}

fn month_key(d: NaiveDate) -> String {
    format!("{:04}-{:02}", d.year(), d.month())
}

fn parse_month(s: &str) -> Result<NaiveDate, String> {
    let s = s.trim();
    let (y, m) = s
        .split_once('-')
        .ok_or_else(|| format!("Not a month: {s:?}."))?;
    let y: i32 = y.parse().map_err(|_| format!("Not a month: {s:?}."))?;
    let m: u32 = m
        .get(..2)
        .unwrap_or(m)
        .parse()
        .map_err(|_| format!("Not a month: {s:?}."))?;
    NaiveDate::from_ymd_opt(y, m, 1).ok_or_else(|| format!("Not a month: {s:?}."))
}

/// How many times a recurring item with this cadence lands in the month starting `m`, given
/// the last day it landed. Weekly and fortnightly items are spread evenly.
fn hits_in_month(cadence: &str, last: NaiveDate, m: PeriodKey) -> f64 {
    match cadence {
        "weekly" => 52.0 / 12.0,
        "every two weeks" => 26.0 / 12.0,
        "twice a month" => 2.0,
        "monthly" => 1.0,
        "quarterly" | "yearly" => {
            let step = if cadence == "quarterly" { 3 } else { 12 };
            let diff = (m.start.year() - last.year()) * 12 + m.start.month0() as i32
                - last.month0() as i32;
            if diff.rem_euclid(step) == 0 {
                1.0
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

impl App {
    fn plan_key(&self, side: Option<&str>) -> Result<&'static str, String> {
        let (key, _) = self.budget_scope_pub(side)?;
        Ok(if key == crate::budget::BUSINESS_KEY {
            BUSINESS_PLAN_KEY
        } else {
            PLAN_KEY
        })
    }

    /// The budget plan as the plan being viewed sees it (an alternate plan keeps only its
    /// differences from the Base plan).
    pub fn budget_plan(&self, side: Option<&str>) -> Result<BudgetPlan, String> {
        let key = self.plan_key(side)?;
        match self.plan_setting(self.active_plan()?, key)? {
            Some(v) => serde_json::from_value(v)
                .map_err(|e| format!("the saved budget plan is unreadable: {e}")),
            None => Ok(BudgetPlan::default()),
        }
    }

    fn save_budget_plan(&self, plan: &BudgetPlan, side: Option<&str>) -> Result<(), String> {
        let key = self.plan_key(side)?;
        match self.active_plan()? {
            Some(p) => {
                let v = serde_json::to_value(plan).map_err(|e| e.to_string())?;
                self.save_plan_setting(p, key, &v)
            }
            None => {
                let json = serde_json::to_string(plan).map_err(|e| e.to_string())?;
                self.db.set_setting(key, &json).map_err(|e| e.to_string())
            }
        }
    }

    /// Plan an amount for some months of a category ("YYYY-MM"). `None` clears those months,
    /// so they fall back to the monthly budget or recurring items again.
    pub fn set_budget_months(
        &self,
        category: &str,
        months: &[String],
        cents: Option<i64>,
        side: Option<&str>,
    ) -> Result<(), String> {
        self.require_edit()?;
        let category = category.trim();
        if category.is_empty() {
            return Err("Choose a category.".into());
        }
        if matches!(cents, Some(c) if c < 0) {
            return Err("A planned amount can't be negative.".into());
        }
        if months.len() > MAX_PERIODS {
            return Err("Too many months at once.".into());
        }
        let mut plan = self.budget_plan(side)?;
        let row = plan.months.entry(category.to_string()).or_default();
        for m in months {
            let key = month_key(parse_month(m)?);
            match cents {
                Some(c) => {
                    row.insert(key, c);
                }
                None => {
                    row.remove(&key);
                }
            }
        }
        if row.is_empty() {
            plan.months.remove(category);
        }
        self.save_budget_plan(&plan, side)
    }

    /// Planned income for an income category, every month; zero removes it.
    pub fn set_planned_income(
        &self,
        category: &str,
        monthly_cents: i64,
        side: Option<&str>,
    ) -> Result<(), String> {
        self.require_edit()?;
        let category = category.trim();
        if category.is_empty() {
            return Err("Choose a category.".into());
        }
        if monthly_cents < 0 {
            return Err("Planned income can't be negative.".into());
        }
        let mut plan = self.budget_plan(side)?;
        if monthly_cents == 0 {
            plan.income.remove(category);
        } else {
            plan.income.insert(category.to_string(), monthly_cents);
        }
        self.save_budget_plan(&plan, side)
    }

    /// The grid for `count` periods of `grain` ("month" or "year") starting with the one holding
    /// `from` ("YYYY-MM-DD", "YYYY-MM" or "YYYY").
    pub fn budget_grid(
        &self,
        from: &str,
        grain: &str,
        count: usize,
        side: Option<&str>,
    ) -> Result<BudgetGrid, String> {
        let g = match grain {
            "month" => Grain::Month,
            "year" => Grain::Year,
            other => return Err(format!("The budget shows months or years, not {other:?}.")),
        };
        let per = if g == Grain::Year { 12 } else { 1 };
        if count == 0 || count * per > MAX_PERIODS {
            return Err(format!("Show between 1 and {} months.", MAX_PERIODS));
        }
        let start_day = match from.len() {
            4 => NaiveDate::from_ymd_opt(
                from.parse().map_err(|_| format!("Not a year: {from:?}."))?,
                1,
                1,
            )
            .ok_or_else(|| format!("Not a year: {from:?}."))?,
            7 => parse_month(from)?,
            _ => crate::parse_day(from)?,
        };
        let today = (self.clock)();
        let this_month = PeriodKey::containing(Grain::Month, today);
        let (_, spend_side) = self.budget_scope_pub(side)?;
        let budgets = self.side_budgets(side)?;
        let plan = self.budget_plan(side)?;
        let first_day = self.db.first_txn_day().map_err(|e| e.to_string())?;
        let first_month = first_day.map(|d| PeriodKey::containing(Grain::Month, d).start);

        // Months behind each shown period.
        let first = PeriodKey::containing(g, start_day);
        let mut periods = vec![];
        let mut months: Vec<Vec<PeriodKey>> = vec![];
        let mut p = first;
        for _ in 0..count {
            let mut ms = vec![];
            let mut m = PeriodKey::containing(Grain::Month, p.start);
            while m.start <= p.end() {
                ms.push(m);
                m = m.next();
            }
            periods.push(if g == Grain::Year {
                format!("{}", p.start.year())
            } else {
                month_key(p.start)
            });
            months.push(ms);
            p = p.next();
        }
        let current = months
            .iter()
            .position(|ms| ms.iter().any(|m| m.start == this_month.start))
            .map(|i| i as i64)
            .unwrap_or(-1);

        // Actuals by month, only for months that can have lines.
        let totals = |m: PeriodKey, metric: Metric| -> Result<BTreeMap<String, i64>, String> {
            if m.start > this_month.start || first_month.is_none_or(|f| m.start < f) {
                return Ok(BTreeMap::new());
            }
            Ok(self
                .db
                .side_category_totals(m, metric, spend_side)
                .map_err(|e| e.to_string())?
                .into_iter()
                .map(|(c, v)| (c, v.cents()))
                .collect())
        };
        let mut income_actual: Vec<Vec<BTreeMap<String, i64>>> = vec![];
        let mut spend_actual: Vec<Vec<BTreeMap<String, i64>>> = vec![];
        for ms in &months {
            let mut inc = vec![];
            let mut sp = vec![];
            for m in ms {
                inc.push(totals(*m, Metric::Income)?);
                sp.push(totals(*m, Metric::Spending)?);
            }
            income_actual.push(inc);
            spend_actual.push(sp);
        }

        // Recurring items found over the last three years (so yearly bills show), by category.
        let window_from = (this_month.start - Duration::days(3 * 366))
            .format("%Y-%m-%d")
            .to_string();
        let recurring = self.recurring(&window_from, &today.format("%Y-%m-%d").to_string())?;
        let want_side = spend_side.map(|s| s.as_str().to_string());
        let mut by_cat: BTreeMap<String, Vec<(String, NaiveDate, i64)>> = BTreeMap::new();
        let mut due: BTreeMap<String, (i64, u32)> = BTreeMap::new();
        for r in &recurring {
            let Some(cat) = r.category.clone() else {
                continue;
            };
            if want_side.as_ref().is_some_and(|s| *s != r.side) {
                continue;
            }
            // The last time it landed anchors the day of the month and, for quarterly and
            // yearly items, which months it falls in.
            let Ok(last) = crate::parse_day(&r.last_seen) else {
                continue;
            };
            if r.cadence == "monthly" {
                let e = due.entry(cat.clone()).or_insert((0, last.day()));
                if r.yearly_cents.abs() > e.0 {
                    *e = (r.yearly_cents.abs(), last.day());
                }
            }
            by_cat
                .entry(cat)
                .or_default()
                .push((r.cadence.clone(), last, r.typical_cents));
        }
        let recurring_in = |cat: &str, m: PeriodKey, income: bool| -> i64 {
            by_cat
                .get(cat)
                .map(|v| {
                    v.iter()
                        .filter(|(_, _, c)| (*c > 0) == income)
                        .map(|(cad, next, c)| {
                            (c.abs() as f64 * hits_in_month(cad, *next, m)).round() as i64
                        })
                        .sum()
                })
                .unwrap_or(0)
        };

        // Groups for spending categories: the person's choice, else a guess from 12 whole months.
        let chosen = self.budget_kinds_pub()?;
        let mut history: Vec<BTreeMap<String, i64>> = vec![];
        if let Some(f) = first_month {
            let mut m = this_month.prev();
            while history.len() < LOOK_BACK && m.start >= f {
                history.push(totals(m, Metric::Spending)?);
                m = m.prev();
            }
            history.reverse();
        }
        let kind_of = |cat: &str| -> BudgetKind {
            chosen.get(cat).copied().unwrap_or_else(|| {
                let h: Vec<i64> = history
                    .iter()
                    .map(|m| m.get(cat).copied().unwrap_or(0))
                    .collect();
                guess_kind(&h)
            })
        };

        // Every category that has an actual, a plan or a recurring item.
        let mut income_cats: BTreeSet<String> = plan.income.keys().cloned().collect();
        let mut spend_cats: BTreeSet<String> = budgets
            .monthly
            .keys()
            .filter(|c| c.as_str() != TOTAL)
            .cloned()
            .collect();
        for (cat, items) in &by_cat {
            for (_, _, c) in items {
                if *c > 0 {
                    income_cats.insert(cat.clone());
                } else {
                    spend_cats.insert(cat.clone());
                }
            }
        }
        for per in &income_actual {
            for m in per {
                income_cats.extend(m.keys().cloned());
            }
        }
        for per in &spend_actual {
            for m in per {
                spend_cats.extend(m.keys().cloned());
            }
        }
        for (cat, ms) in &plan.months {
            if ms.is_empty() || income_cats.contains(cat) || spend_cats.contains(cat) {
                continue;
            }
            spend_cats.insert(cat.clone());
        }

        let build = |cat: &str, income: bool| -> GridRow {
            let base = if income {
                plan.income.get(cat).copied()
            } else {
                budgets.monthly.get(cat).copied()
            };
            let set = plan.months.get(cat);
            let mut cells = vec![];
            for (i, ms) in months.iter().enumerate() {
                let actual_src = if income {
                    &income_actual[i]
                } else {
                    &spend_actual[i]
                };
                let actual: i64 = actual_src
                    .iter()
                    .map(|m| m.get(cat).copied().unwrap_or(0))
                    .sum();
                let mut planned = 0;
                let mut sources = BTreeSet::new();
                for m in ms {
                    let (v, src) = if let Some(v) = set.and_then(|s| s.get(&month_key(m.start))) {
                        (*v, "set")
                    } else if let Some(v) = base {
                        (v, "budget")
                    } else {
                        let r = recurring_in(cat, *m, income);
                        (r, if r > 0 { "recurring" } else { "" })
                    };
                    planned += v;
                    if !src.is_empty() {
                        sources.insert(src);
                    }
                }
                let source = match sources.len() {
                    0 => String::new(),
                    1 => sources.into_iter().next().unwrap_or_default().to_string(),
                    _ => "mixed".to_string(),
                };
                cells.push(GridCell {
                    actual_cents: actual.max(0),
                    planned_cents: planned,
                    source,
                });
            }
            let budgeted = cells.iter().any(|c| c.planned_cents > 0);
            let group = if income {
                "income".to_string()
            } else {
                match kind_of(cat) {
                    BudgetKind::Fixed => "fixed",
                    BudgetKind::Flexible => "flexible",
                    BudgetKind::NonMonthly => "nonMonthly",
                }
                .to_string()
            };
            GridRow {
                category: cat.to_string(),
                group,
                due_day: due.get(cat).map(|d| d.1),
                budgeted,
                cells,
            }
        };

        let mut rows: Vec<GridRow> = vec![];
        for c in &income_cats {
            rows.push(build(c, true));
        }
        for c in spend_cats
            .iter()
            .filter(|c| !income_cats.contains(*c) || budgets.monthly.contains_key(*c))
        {
            rows.push(build(c, false));
        }
        // Within a group: bills by due day first, then the rest by name.
        rows.sort_by(|a, b| {
            let order = |g: &str| match g {
                "income" => 0,
                "fixed" => 1,
                "flexible" => 2,
                _ => 3,
            };
            order(&a.group)
                .cmp(&order(&b.group))
                .then(a.due_day.unwrap_or(99).cmp(&b.due_day.unwrap_or(99)))
                .then(a.category.cmp(&b.category))
        });
        Ok(BudgetGrid {
            grain: grain.to_string(),
            periods,
            current,
            rows,
        })
    }
}
