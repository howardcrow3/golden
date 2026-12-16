//! Explore simulated futures: every Monte Carlo run of the plan as its own future, grouped
//! by how it ended, with the spread of ages when money ran out, and any one future replayed
//! year by year with a plain account of why it went the way it did.
use crate::montecarlo::{self, MonteCarloResult, ReturnModel, Trial};
use crate::params::{Assumptions, Picks};
use crate::projection::PlanInput;
use crate::scenario::{self, ResolvedInputs};
use fin_core::Money;
use serde::Serialize;

/// Runs when the person has not picked a number.
pub const DEFAULT_RUNS: usize = 500;
pub const MIN_RUNS: usize = 100;
pub const MAX_RUNS: usize = 2_000;
/// Years counted as "the first years" when judging sequence-of-returns luck.
const EARLY_YEARS: usize = 10;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FuturesView {
    pub runs: usize,
    pub seed: u64,
    pub success_rate: f64,
    /// The return and volatility the runs drew from, after inflation.
    pub real_return: f64,
    pub volatility: f64,
    pub horizon_age: i32,
    /// Calendar year and first person's age of the first plan year.
    pub start_year: i32,
    pub start_age: i32,
    /// Groups of futures for the outcome chart: first the ones that ran out, then ten equal
    /// steps of ending savings among the ones that lasted.
    pub groups: Vec<FutureGroup>,
    /// Every future, worst first (ran out soonest, then smallest ending savings).
    pub futures: Vec<FutureSummary>,
    /// Positions in `futures` of the best, middle and worst.
    pub best: usize,
    pub median: usize,
    pub worst: usize,
    /// How many futures ran out at each age, youngest first.
    pub depletion_ages: Vec<AgeCount>,
    pub median_depletion_age: Option<i32>,
    /// Average return of the first ten years across every future, to compare one against.
    pub typical_early_return: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FutureGroup {
    pub label: String,
    /// True for the group of futures that ran out of money.
    pub ran_out: bool,
    pub from_cents: i64,
    pub to_cents: i64,
    /// Positions in `FuturesView::futures`.
    pub members: Vec<usize>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FutureSummary {
    /// The run number (from 1), stable for a given number of runs and seed.
    pub trial: usize,
    /// Where it falls from worst (0) to best (100).
    pub percentile: f64,
    pub final_cents: i64,
    pub depleted_year: Option<i32>,
    pub depleted_age: Option<i32>,
    /// Savings at the end of each year, for a sparkline.
    pub balances: Vec<i64>,
    pub average_return: f64,
    pub early_return: f64,
    pub worst_return: f64,
    pub worst_year: i32,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgeCount {
    pub age: i32,
    pub count: usize,
}

/// One future, year by year.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FutureDetail {
    pub summary: FutureSummary,
    pub rows: Vec<FutureYear>,
    /// Plain sentences on why it went the way it did, most important first.
    pub story: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FutureYear {
    pub year: i32,
    pub age: i32,
    /// Real market return that year.
    pub market_return: f64,
    pub start_cents: i64,
    /// Wages and Social Security.
    pub income_cents: i64,
    pub spending_cents: i64,
    pub taxes_cents: i64,
    pub withdrawals_cents: i64,
    pub end_cents: i64,
    /// Spending that could not be covered (the year money ran out and after).
    pub short: bool,
}

struct Run {
    plan: PlanInput,
    inputs: ResolvedInputs,
    mc: MonteCarloResult,
}

fn simulate(base: &PlanInput, picks: &Picks, runs: usize, seed: u64) -> Result<Run, String> {
    let (plan, inputs) =
        scenario::resolve(base, &Assumptions::defaults(), picks).map_err(|e| e.to_string())?;
    let mc = montecarlo::run(
        &plan,
        ReturnModel {
            mean: inputs.real_return,
            stdev: inputs.volatility,
        },
        runs.clamp(MIN_RUNS, MAX_RUNS),
        seed,
    );
    Ok(Run { plan, inputs, mc })
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

/// Worst first: ran out sooner is worse, then less left at the end.
fn order(trials: &[Trial]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..trials.len()).collect();
    idx.sort_by(|&a, &b| {
        let (ta, tb) = (&trials[a], &trials[b]);
        let key = |t: &Trial| t.depleted_year.unwrap_or(i32::MAX);
        key(ta)
            .cmp(&key(tb))
            .then(ta.final_balance.cmp(&tb.final_balance))
            .then(a.cmp(&b))
    });
    idx
}

fn summary(t: &Trial, trial: usize, percentile: f64, start_year: i32) -> FutureSummary {
    let (wi, worst) = t
        .returns
        .iter()
        .copied()
        .enumerate()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((0, 0.0));
    FutureSummary {
        trial,
        percentile,
        final_cents: t.final_balance.cents(),
        depleted_year: t.depleted_year,
        depleted_age: t.depleted_age,
        balances: t.balances.iter().map(|m| m.cents()).collect(),
        average_return: mean(&t.returns),
        early_return: mean(&t.returns[..t.returns.len().min(EARLY_YEARS)]),
        worst_return: worst,
        worst_year: start_year + wi as i32,
    }
}

/// Every simulated future of the plan, grouped for the outcome chart.
pub fn explore(
    base: &PlanInput,
    picks: &Picks,
    runs: usize,
    seed: u64,
) -> Result<FuturesView, String> {
    let r = simulate(base, picks, runs, seed)?;
    let trials = &r.mc.trials;
    let n = trials.len();
    let start_age = r.plan.people.first().map_or(0, |p| {
        p.age_on(fin_core::NaiveDate::from_ymd_opt(r.plan.start_year, 12, 31).unwrap())
    });
    let ordered = order(trials);
    let futures: Vec<FutureSummary> = ordered
        .iter()
        .enumerate()
        .map(|(pos, &i)| {
            let pct = if n > 1 {
                pos as f64 * 100.0 / (n - 1) as f64
            } else {
                50.0
            };
            summary(&trials[i], i + 1, pct, r.plan.start_year)
        })
        .collect();

    let mut groups = vec![];
    let failed: Vec<usize> = (0..n)
        .filter(|&p| futures[p].depleted_year.is_some())
        .collect();
    if !failed.is_empty() {
        groups.push(FutureGroup {
            label: "Ran out of money".into(),
            ran_out: true,
            from_cents: 0,
            to_cents: 0,
            members: failed.clone(),
        });
    }
    let lasted: Vec<usize> = (0..n)
        .filter(|&p| futures[p].depleted_year.is_none())
        .collect();
    if !lasted.is_empty() {
        let top = lasted
            .iter()
            .map(|&p| futures[p].final_cents)
            .max()
            .unwrap_or(0)
            .max(1);
        let mut buckets: Vec<Vec<usize>> = vec![vec![]; 10];
        for &p in &lasted {
            let k = ((futures[p].final_cents.max(0) as i128 * 10) / (top as i128 + 1)) as usize;
            buckets[k.min(9)].push(p);
        }
        for (k, members) in buckets.into_iter().enumerate() {
            let from = top * k as i64 / 10;
            let to = top * (k as i64 + 1) / 10;
            groups.push(FutureGroup {
                label: format!("{} to {}", short_money(from), short_money(to)),
                ran_out: false,
                from_cents: from,
                to_cents: to,
                members,
            });
        }
    }

    let failed_ages: Vec<i32> = failed
        .iter()
        .filter_map(|&p| futures[p].depleted_age)
        .collect();
    let median_depletion_age = if failed_ages.is_empty() {
        None
    } else {
        let mut a = failed_ages.clone();
        a.sort();
        Some(a[a.len() / 2])
    };
    let early: Vec<f64> = futures.iter().map(|f| f.early_return).collect();
    Ok(FuturesView {
        runs: n,
        seed,
        success_rate: r.mc.success_rate,
        real_return: r.inputs.real_return,
        volatility: r.inputs.volatility,
        horizon_age: r.inputs.horizon_age,
        start_year: r.plan.start_year,
        start_age,
        groups,
        best: n.saturating_sub(1),
        median: n / 2,
        worst: 0,
        depletion_ages: r
            .mc
            .depletion_ages
            .iter()
            .map(|b| AgeCount {
                age: b.age,
                count: b.count,
            })
            .collect(),
        median_depletion_age,
        typical_early_return: mean(&early),
        futures,
    })
}

/// One future (`trial` is its run number, from 1), replayed year by year.
pub fn detail(
    base: &PlanInput,
    picks: &Picks,
    runs: usize,
    seed: u64,
    trial: usize,
) -> Result<FutureDetail, String> {
    let r = simulate(base, picks, runs, seed)?;
    let trials = &r.mc.trials;
    let Some(t) = trial.checked_sub(1).and_then(|i| trials.get(i)) else {
        return Err(format!("There is no simulated future number {trial}."));
    };
    let ordered = order(trials);
    let pos = ordered.iter().position(|&i| i + 1 == trial).unwrap_or(0);
    let n = trials.len();
    let pct = if n > 1 {
        pos as f64 * 100.0 / (n - 1) as f64
    } else {
        50.0
    };
    let s = summary(t, trial, pct, r.plan.start_year);
    let p = montecarlo::replay(&r.plan, t);
    let mut start = r.plan.accounts.total().cents();
    let rows: Vec<FutureYear> = p
        .rows
        .iter()
        .enumerate()
        .map(|(i, y)| {
            let row = FutureYear {
                year: y.year,
                age: y.age,
                market_return: t.returns.get(i).copied().unwrap_or(0.0),
                start_cents: start,
                income_cents: (y.earned + y.social_security).cents(),
                spending_cents: y.spending.cents(),
                taxes_cents: y.taxes.cents(),
                withdrawals_cents: y.withdrawals.cents(),
                end_cents: y.end_balance.cents(),
                short: p.depleted_year.is_some_and(|d| y.year >= d),
            };
            start = y.end_balance.cents();
            row
        })
        .collect();
    let typical_early = mean(
        &trials
            .iter()
            .map(|t| mean(&t.returns[..t.returns.len().min(EARLY_YEARS)]))
            .collect::<Vec<_>>(),
    );
    let story = story(
        &s,
        &rows,
        r.inputs.real_return,
        typical_early,
        r.plan.annual_spending,
    );
    Ok(FutureDetail {
        summary: s,
        rows,
        story,
    })
}

fn pct(x: f64) -> String {
    format!("{:.1}%", x * 100.0)
}

/// "$1.2M", "$450K", "$900": short labels for chart groups.
pub fn short_money(cents: i64) -> String {
    let d = cents as f64 / 100.0;
    let a = d.abs();
    let sign = if d < 0.0 { "-" } else { "" };
    if a >= 1_000_000.0 {
        format!("{sign}${:.1}M", a / 1_000_000.0)
    } else if a >= 1_000.0 {
        format!("{sign}${:.0}K", a / 1_000.0)
    } else {
        format!("{sign}${a:.0}")
    }
}

fn story(
    s: &FutureSummary,
    rows: &[FutureYear],
    assumed: f64,
    typical_early: f64,
    spending: Money,
) -> Vec<String> {
    let mut out = vec![];
    let early_n = rows.len().min(EARLY_YEARS);
    match (s.depleted_year, s.depleted_age) {
        (Some(y), Some(a)) => out.push(format!(
            "Savings ran out in {y}, at age {a}. From then on spending could not be fully covered."
        )),
        (Some(y), None) => out.push(format!("Savings ran out in {y}.")),
        _ => out.push(format!(
            "The money lasted the whole plan, ending with {} in today's dollars.",
            short_money(s.final_cents)
        )),
    }
    let gap = s.early_return - typical_early;
    if gap <= -0.02 {
        out.push(format!(
            "Bad luck early: the first {early_n} years returned {} a year after inflation, against {} in a typical future. Losses while withdrawing are hard to win back (sequence-of-returns risk).",
            pct(s.early_return),
            pct(typical_early)
        ));
    } else if gap >= 0.02 {
        out.push(format!(
            "Good luck early: the first {early_n} years returned {} a year after inflation, against {} in a typical future.",
            pct(s.early_return),
            pct(typical_early)
        ));
    }
    if let Some(w) = rows.iter().find(|r| r.year == s.worst_year) {
        out.push(format!(
            "The worst year was {} (age {}), when the market returned {}.",
            w.year,
            w.age,
            pct(s.worst_return)
        ));
    }
    let diff = s.average_return - assumed;
    out.push(format!(
        "Across the whole plan, returns averaged {} a year after inflation; the plan assumes {}{}.",
        pct(s.average_return),
        pct(assumed),
        if diff.abs() < 0.005 {
            String::new()
        } else if diff < 0.0 {
            ", so this future was below average".into()
        } else {
            ", so this future was above average".into()
        }
    ));
    if s.depleted_year.is_some() {
        if let Some(peak) = rows
            .iter()
            .filter(|r| !r.short)
            .max_by_key(|r| r.withdrawals_cents)
        {
            if peak.start_cents > 0 && peak.withdrawals_cents > 0 {
                let rate = peak.withdrawals_cents as f64 / peak.start_cents as f64;
                if rate > 0.05 {
                    out.push(format!(
                        "In {} withdrawals were {} of savings, well above the 4% often thought sustainable.",
                        peak.year,
                        pct(rate)
                    ));
                }
            }
        }
        out.push(format!(
            "Spending less (the plan uses {} a year), working longer or saving more would make futures like this one less likely.",
            short_money(spending.cents())
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projection::fixtures::couple;

    fn picks() -> Picks {
        Picks::default()
    }

    #[test]
    fn every_future_is_in_exactly_one_group() {
        let v = explore(&couple(), &picks(), 200, 5).unwrap();
        assert_eq!(v.runs, 200);
        assert_eq!(v.futures.len(), 200);
        let mut all: Vec<usize> = v.groups.iter().flat_map(|g| g.members.clone()).collect();
        all.sort();
        assert_eq!(all, (0..200).collect::<Vec<_>>());
    }

    #[test]
    fn futures_go_from_worst_to_best() {
        let v = explore(&couple(), &picks(), 200, 5).unwrap();
        let w = &v.futures[v.worst];
        let b = &v.futures[v.best];
        assert!(w.final_cents <= b.final_cents);
        for pair in v.futures.windows(2) {
            match (pair[0].depleted_year, pair[1].depleted_year) {
                (Some(a), Some(b)) => assert!(a <= b),
                (None, Some(_)) => panic!("a lasting future came before one that ran out"),
                (Some(_), None) => {}
                (None, None) => assert!(pair[0].final_cents <= pair[1].final_cents),
            }
        }
        assert_eq!(v.futures[0].percentile, 0.0);
        assert_eq!(v.futures[199].percentile, 100.0);
    }

    #[test]
    fn runs_are_clamped_and_the_seed_repeats() {
        let a = explore(&couple(), &picks(), 5, 9).unwrap();
        assert_eq!(a.runs, MIN_RUNS);
        let b = explore(&couple(), &picks(), 5, 9).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn depletion_ages_match_the_ran_out_group() {
        let mut p = couple();
        p.annual_spending = Money::from_dollars(150_000);
        let v = explore(&p, &picks(), 200, 6).unwrap();
        let g = v.groups.iter().find(|g| g.ran_out).expect("some ran out");
        assert_eq!(
            v.depletion_ages.iter().map(|a| a.count).sum::<usize>(),
            g.members.len()
        );
        assert!(v.median_depletion_age.is_some());
        assert!(v.success_rate < 1.0);
    }

    #[test]
    fn a_detail_replays_the_same_future() {
        let v = explore(&couple(), &picks(), 150, 2).unwrap();
        let s = &v.futures[v.median];
        let d = detail(&couple(), &picks(), 150, 2, s.trial).unwrap();
        assert_eq!(&d.summary, s);
        assert_eq!(d.rows.last().unwrap().end_cents, s.final_cents);
        assert_eq!(d.rows.len(), s.balances.len());
        for w in d.rows.windows(2) {
            assert_eq!(w[1].start_cents, w[0].end_cents);
        }
        assert!(!d.story.is_empty());
    }

    #[test]
    fn a_failed_future_explains_when_it_ran_out() {
        let mut p = couple();
        p.annual_spending = Money::from_dollars(150_000);
        let v = explore(&p, &picks(), 200, 6).unwrap();
        let w = &v.futures[v.worst];
        assert!(w.depleted_year.is_some());
        let d = detail(&p, &picks(), 200, 6, w.trial).unwrap();
        assert!(
            d.story[0].starts_with("Savings ran out in"),
            "{:?}",
            d.story
        );
        assert!(d.rows.iter().any(|r| r.short));
    }

    #[test]
    fn an_unknown_future_is_an_error() {
        assert!(detail(&couple(), &picks(), 100, 1, 0).is_err());
        assert!(detail(&couple(), &picks(), 100, 1, 101).is_err());
    }

    #[test]
    fn short_money_reads_well() {
        assert_eq!(short_money(123_456_789), "$1.2M");
        assert_eq!(short_money(45_000_000), "$450K");
        assert_eq!(short_money(90_000), "$900");
    }
}
