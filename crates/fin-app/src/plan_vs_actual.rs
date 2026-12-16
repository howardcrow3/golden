//! Plan vs actual: your real savings, month by month, drawn on the path the plan set out for
//! them from a start date, with how far ahead or behind you are.
//!
//! The plan's path is the plan being viewed, started on the start date from the savings you
//! really had then (cash, taxable, tax-deferred and tax-free accounts, as the statements show
//! them). The plan works in today's dollars, so its path is grown by an inflation assumption to
//! be compared with real balances. The range is the plan's Monte Carlo 10th to 90th percentile.
//!
//! Nothing has to be entered: the start date defaults to when progress tracking began, or else
//! to the first month with statements (at most ten years back), and inflation to 2.5%. Both are
//! labelled as defaults and can be changed.
use crate::App;
use chrono::{Datelike, Months, NaiveDate};
use fin_core::Money;
use fin_plan::params::Assumptions;
use fin_plan::projection::Accounts;
use fin_plan::scenario;
use serde::{Deserialize, Serialize};

const KEY: &str = "plan_vs_actual";
/// The longest look back, in months.
const MAX_MONTHS: u32 = 120;
pub const DEFAULT_INFLATION: f64 = 0.025;
const RUNS: usize = 300;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanVsActualSettings {
    /// yyyy-mm-dd, or None for the default.
    #[serde(default)]
    pub start: Option<String>,
    /// Yearly inflation, or None for the default.
    #[serde(default)]
    pub inflation: Option<f64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanVsActual {
    /// True while no household is saved: the path is the example plan's.
    pub example: bool,
    /// The start date used, and the one used when none is chosen.
    pub start: String,
    pub default_start: String,
    /// "chosen", "tracking" (when progress tracking began), "statements" (first month with
    /// statements) or "today" (no statements yet).
    pub start_source: String,
    pub inflation: f64,
    pub default_inflation: f64,
    /// Savings on the start date that the plan starts from.
    pub start_savings_cents: i64,
    /// Month by month from the start to today.
    pub months: Vec<MonthPoint>,
    /// The plan's path from today on, a point a year, for the rest of the chart.
    pub ahead_path: Vec<PathPoint>,
    /// Latest actual savings minus the plan's figure for that day; positive is ahead.
    pub ahead_cents: i64,
    /// `ahead_cents` as a share of the plan's figure.
    pub ahead_share: f64,
    /// "ahead", "behind" or "on track" (within 2% of the plan), or "no data".
    pub status: String,
    /// Whether the latest actual figure is inside the plan's usual range.
    pub within_range: bool,
    /// Your own savings check-ins (from progress tracking), each against the plan's figure.
    pub check_ins: Vec<CheckIn>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MonthPoint {
    pub month: String,
    pub end: String,
    /// Cash, taxable, tax-deferred and tax-free accounts at the month's end (or today).
    pub actual_cents: i64,
    /// Everything held less everything owed, for reference.
    pub net_worth_cents: i64,
    pub plan_cents: i64,
    pub low_cents: i64,
    pub high_cents: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PathPoint {
    pub date: String,
    pub age: i32,
    pub plan_cents: i64,
    pub low_cents: i64,
    pub high_cents: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CheckIn {
    pub date: String,
    pub note: String,
    pub savings_cents: i64,
    pub plan_cents: i64,
}

/// The plan's path from a start value: year-end values in today's dollars, with year `i`
/// ending `i + 1` years after the start.
struct Path {
    start: NaiveDate,
    start_cents: i64,
    plan: Vec<i64>,
    low: Vec<i64>,
    high: Vec<i64>,
    ages: Vec<i32>,
    inflation: f64,
}

impl Path {
    fn years_after(&self, day: NaiveDate) -> f64 {
        (day - self.start).num_days().max(0) as f64 / 365.25
    }

    /// (plan, low, high) on `day`, in that day's dollars.
    fn on(&self, day: NaiveDate) -> (i64, i64, i64) {
        let t = self.years_after(day);
        let grow = (1.0 + self.inflation).powf(t);
        let at = |v: &[i64]| -> i64 {
            if v.is_empty() {
                return self.start_cents;
            }
            let i = t.floor() as usize;
            let frac = t - t.floor();
            let before = if i == 0 {
                self.start_cents
            } else {
                v[(i - 1).min(v.len() - 1)]
            };
            let after = v[i.min(v.len() - 1)];
            let real = before as f64 + (after - before) as f64 * frac;
            (real * grow).round() as i64
        };
        (at(&self.plan), at(&self.low), at(&self.high))
    }
}

fn parse_day(s: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d")
        .map_err(|_| format!("Start date: use a date like 2025-01-01 (got \"{s}\")."))
}

fn months_between(a: NaiveDate, b: NaiveDate) -> u32 {
    ((b.year() - a.year()) * 12 + b.month() as i32 - a.month() as i32).max(0) as u32
}

impl App {
    pub fn plan_vs_actual_settings(&self) -> Result<PlanVsActualSettings, String> {
        match self.db.get_setting(KEY).map_err(|e| e.to_string())? {
            Some(raw) if !raw.trim().is_empty() => {
                serde_json::from_str(&raw).map_err(|e| e.to_string())
            }
            _ => Ok(PlanVsActualSettings::default()),
        }
    }

    /// Save the start date and inflation (None for the defaults).
    pub fn save_plan_vs_actual_settings(&self, s: &PlanVsActualSettings) -> Result<(), String> {
        self.require_edit()?;
        let today = (self.clock)();
        if let Some(d) = &s.start {
            let d = parse_day(d)?;
            if d > today {
                return Err("Start date: pick a day that has already happened.".into());
            }
        }
        if let Some(i) = s.inflation {
            if !(-0.05..=0.20).contains(&i) {
                return Err("Inflation: pick a yearly rate between -5% and 20%.".into());
            }
        }
        self.db
            .set_setting(KEY, &serde_json::to_string(s).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())
    }

    /// Where the comparison starts when none is chosen, and why.
    fn default_start(&self, today: NaiveDate) -> Result<(NaiveDate, &'static str), String> {
        if let Some(started) = self.progress_started()? {
            return Ok((started.min(today), "tracking"));
        }
        let s = self.net_worth_series("month", 2, None, None)?;
        if let Some(first) = s.first_day.as_deref() {
            let first = parse_day(first)?;
            let earliest = today
                .checked_sub_months(Months::new(MAX_MONTHS))
                .unwrap_or(first);
            return Ok((first.max(earliest).min(today), "statements"));
        }
        Ok((today, "today"))
    }

    pub fn plan_vs_actual(&self) -> Result<PlanVsActual, String> {
        let today = (self.clock)();
        let settings = self.plan_vs_actual_settings()?;
        let (default_start, default_source) = self.default_start(today)?;
        let (mut start, mut source) = match settings.start.as_deref() {
            Some(d) => (parse_day(d)?.min(today), "chosen"),
            None => (default_start, default_source),
        };
        let inflation = settings.inflation.unwrap_or(DEFAULT_INFLATION);

        // Month-end balances from the start month to today.
        let months = (months_between(start, today) + 1).min(MAX_MONTHS);
        let series = self.net_worth_series("month", months, None, None)?;
        let first_data = series.first_day.as_deref().map(parse_day).transpose()?;
        if first_data.is_none() && source != "chosen" {
            start = today;
            source = "today";
        }
        let savings = |assets: &[i64]| assets.iter().take(4).sum::<i64>();
        let start_period = series
            .periods
            .iter()
            .find(|p| p.end.as_str() >= start.format("%Y-%m-%d").to_string().as_str());

        // The plan, started on the start date from the savings held then.
        let example = !self.household_is_saved()?;
        let (mut plan, picks) = self.plan(today)?;
        let (start_accounts, start_cents) = match (start_period, first_data) {
            (Some(p), Some(_)) if savings(&p.assets) > 0 => (
                Accounts {
                    cash: Money::from_cents(p.assets[0]),
                    taxable: Money::from_cents(p.assets[1]),
                    taxable_gain_share: plan.accounts.taxable_gain_share,
                    traditional: Money::from_cents(p.assets[2]),
                    roth: Money::from_cents(p.assets[3]),
                },
                savings(&p.assets),
            ),
            // No statements: the plan's own balances (the household's, or the example's).
            _ => {
                let a = plan.accounts;
                (a, a.total().cents())
            }
        };
        plan.accounts = start_accounts;
        let this_year = today.year();
        if start.year() < this_year {
            plan.start_year = start.year();
            // Income that is already going on today was going on at the start too.
            for s in &mut plan.streams {
                if s.start_year <= this_year {
                    s.start_year = s.start_year.min(start.year());
                }
            }
        }
        let r = scenario::run(
            &plan,
            &Assumptions::defaults(),
            &picks,
            RUNS,
            fin_plan::quickplan::SEED,
        )
        .map_err(|e| e.to_string())?;
        // The path starts where its first balance was read: the start month's end.
        let anchor = match (start_period, first_data) {
            (Some(p), Some(_)) if savings(&p.assets) > 0 => parse_day(&p.end)?,
            _ => start,
        };
        let path = Path {
            start: anchor,
            start_cents,
            plan: r
                .projection
                .rows
                .iter()
                .map(|y| y.end_balance.cents())
                .collect(),
            low: r.monte_carlo.bands.iter().map(|b| b.p10.cents()).collect(),
            high: r.monte_carlo.bands.iter().map(|b| b.p90.cents()).collect(),
            ages: r.projection.rows.iter().map(|y| y.age).collect(),
            inflation,
        };

        let mut points = vec![];
        if first_data.is_some() {
            for p in &series.periods {
                let end = parse_day(&p.end)?;
                if end < start {
                    continue;
                }
                let (plan_c, low, high) = path.on(end);
                points.push(MonthPoint {
                    month: p.period.clone(),
                    end: p.end.clone(),
                    actual_cents: savings(&p.assets),
                    net_worth_cents: p.net_worth_cents,
                    plan_cents: plan_c,
                    low_cents: low.min(plan_c),
                    high_cents: high.max(plan_c),
                });
            }
        }

        let mut ahead_path = vec![];
        let elapsed = path.years_after(today).floor() as usize;
        for (i, age) in path.ages.iter().enumerate().skip(elapsed) {
            let Some(day) = path
                .start
                .checked_add_months(Months::new(12 * (i as u32 + 1)))
            else {
                break;
            };
            let (plan_c, low, high) = path.on(day);
            ahead_path.push(PathPoint {
                date: day.format("%Y-%m-%d").to_string(),
                age: *age,
                plan_cents: plan_c,
                low_cents: low.min(plan_c),
                high_cents: high.max(plan_c),
            });
        }

        let check_ins: Vec<CheckIn> = self
            .journal_entries()?
            .into_iter()
            .filter_map(|e| {
                let d = parse_day(&e.date).ok()?;
                (d >= start).then(|| CheckIn {
                    plan_cents: path.on(d).0,
                    date: e.date,
                    note: e.note,
                    savings_cents: e.savings_cents,
                })
            })
            .collect();

        // The latest figure: the last month, or a later check-in.
        let latest = points.last().map(|p| {
            (
                p.end.clone(),
                p.actual_cents,
                p.plan_cents,
                p.low_cents,
                p.high_cents,
            )
        });
        let latest = match (latest, check_ins.last()) {
            (Some(m), Some(c)) if c.date > m.0 => {
                let (_, lo, hi) = path.on(parse_day(&c.date)?);
                Some((c.date.clone(), c.savings_cents, c.plan_cents, lo, hi))
            }
            (None, Some(c)) => {
                let (_, lo, hi) = path.on(parse_day(&c.date)?);
                Some((c.date.clone(), c.savings_cents, c.plan_cents, lo, hi))
            }
            (m, _) => m,
        };
        let (ahead_cents, ahead_share, status, within_range) = match latest {
            Some((day, actual, plan_c, lo, hi))
                if day.as_str() > start.format("%Y-%m-%d").to_string().as_str() =>
            {
                let ahead = actual - plan_c;
                let share = if plan_c != 0 {
                    ahead as f64 / plan_c.abs() as f64
                } else {
                    0.0
                };
                let status = if share.abs() < 0.02 {
                    "on track"
                } else if ahead > 0 {
                    "ahead"
                } else {
                    "behind"
                };
                (
                    ahead,
                    share,
                    status,
                    actual >= lo.min(plan_c) && actual <= hi.max(plan_c),
                )
            }
            _ => (0, 0.0, "no data", true),
        };

        Ok(PlanVsActual {
            example,
            start: start.format("%Y-%m-%d").to_string(),
            default_start: default_start.format("%Y-%m-%d").to_string(),
            start_source: source.into(),
            inflation,
            default_inflation: DEFAULT_INFLATION,
            start_savings_cents: start_cents,
            months: points,
            ahead_path,
            ahead_cents,
            ahead_share,
            status: status.into(),
            within_range,
            check_ins,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    fn path(inflation: f64) -> Path {
        Path {
            start: d(2025, 1, 1),
            start_cents: 1_000,
            plan: vec![2_000, 3_000],
            low: vec![1_000, 1_000],
            high: vec![3_000, 5_000],
            ages: vec![60, 61],
            inflation,
        }
    }

    #[test]
    fn the_path_starts_at_the_start_value_and_reaches_each_year() {
        let p = path(0.0);
        assert_eq!(p.on(d(2025, 1, 1)).0, 1_000);
        let half = p.on(d(2025, 7, 2)).0;
        assert!((1_480..=1_520).contains(&half), "{half}");
        // Past the end it stays at the last value.
        assert_eq!(p.on(d(2040, 1, 1)).0, 3_000);
    }

    #[test]
    fn inflation_grows_the_path_into_each_days_dollars() {
        let p = path(0.10);
        let (plan, _, _) = p.on(d(2026, 1, 1));
        assert!((2_180..=2_220).contains(&plan), "{plan}");
    }

    #[test]
    fn months_between_counts_calendar_months() {
        assert_eq!(months_between(d(2025, 11, 30), d(2026, 2, 1)), 3);
        assert_eq!(months_between(d(2026, 2, 1), d(2025, 11, 30)), 0);
    }
}
