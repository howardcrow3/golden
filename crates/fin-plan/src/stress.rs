//! Stress tests: the plan through a few bad stretches that averages hide, such as a crash the
//! year you retire or a decade of flat returns. Each is one fixed path of real returns (after
//! inflation), so the result is a plain yes or no with the money left at the end.
use crate::params::{Assumptions, Picks};
use crate::projection::{project, PlanInput};
use crate::scenario;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StressRow {
    pub key: String,
    pub name: String,
    /// What happens to returns, in words.
    pub what: String,
    pub succeeded: bool,
    pub depleted_year: Option<i32>,
    /// Money left at the end, in today's dollars.
    pub final_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StressResult {
    /// The year the stress starts: the first year after the last paycheck.
    pub retire_year: i32,
    /// The steady return the other paths are compared with.
    pub base_return: f64,
    pub rows: Vec<StressRow>,
}

/// The first year without pay from work (pensions and rent don't count as work).
pub fn retire_year(plan: &PlanInput) -> i32 {
    plan.streams
        .iter()
        .filter(|s| !s.pension && !s.public_pension && !s.military_pension && !s.payroll_exempt)
        .map(|s| s.end_year + 1)
        .max()
        .unwrap_or(plan.start_year)
        .max(plan.start_year)
}

pub fn run(base: &PlanInput, picks: &Picks) -> Result<StressResult, String> {
    let (plan, r) =
        scenario::resolve(base, &Assumptions::defaults(), picks).map_err(|e| e.to_string())?;
    let g = r.real_return;
    let at = (retire_year(&plan) - plan.start_year).max(0) as usize;
    type Path = Box<dyn Fn(usize) -> f64>;
    let paths: Vec<(&str, &str, String, Path)> = vec![
        (
            "steady",
            "Steady returns",
            format!("{:.1}% a year after inflation, every year", g * 100.0),
            Box::new(move |_| g),
        ),
        (
            "crash",
            "A crash the year you retire",
            "Investments fall 30% in your first year of retirement, then grow as usual".into(),
            Box::new(move |y| if y == at { -0.30 } else { g }),
        ),
        (
            "two_bad",
            "Two bad years at the start",
            "Down 20% then 15% in your first two years of retirement".into(),
            Box::new(move |y| {
                if y == at {
                    -0.20
                } else if y == at + 1 {
                    -0.15
                } else {
                    g
                }
            }),
        ),
        (
            "lost_decade",
            "A lost decade",
            "No growth after inflation for the first ten years of retirement".into(),
            Box::new(move |y| if y >= at && y < at + 10 { 0.0 } else { g }),
        ),
        (
            "low",
            "Lower returns throughout",
            format!(
                "{:.1}% a year after inflation, every year",
                (g - 0.02) * 100.0
            ),
            Box::new(move |_| g - 0.02),
        ),
    ];
    let rows = paths
        .into_iter()
        .map(|(key, name, what, f)| {
            let p = project(&plan, &*f);
            StressRow {
                key: key.into(),
                name: name.into(),
                what,
                succeeded: p.succeeded(),
                depleted_year: p.depleted_year,
                final_cents: p.final_balance().cents(),
            }
        })
        .collect();
    Ok(StressResult {
        retire_year: plan.start_year + at as i32,
        base_return: g,
        rows,
    })
}
