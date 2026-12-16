//! The Simulated futures screen: every Monte Carlo run of the plan being viewed, and any one of
//! them replayed year by year. Before a household is saved it explores the example plan, and
//! says so.
use crate::App;
use chrono::NaiveDate;
use fin_plan::futures::{self, FutureDetail, FuturesView};
use fin_plan::params::Picks;
use fin_plan::projection::PlanInput;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SimulatedFutures {
    /// True while the household has not been saved: the futures are the example plan's.
    pub example: bool,
    /// The run count and seed used when none is picked.
    pub default_runs: usize,
    pub default_seed: u64,
    #[serde(flatten)]
    pub view: FuturesView,
}

/// What a run needs, taken under the app lock so the heavy part can run without it.
pub struct FuturesInput {
    pub plan: PlanInput,
    pub picks: Picks,
    pub example: bool,
}

impl App {
    pub fn futures_input(&self, today: NaiveDate) -> Result<FuturesInput, String> {
        let (plan, picks) = self.plan(today)?;
        Ok(FuturesInput {
            plan,
            picks,
            example: !self.household_is_saved()?,
        })
    }
}

/// `runs` and `seed` of None use the defaults (500 runs, the plan's usual seed).
pub fn explore(
    i: &FuturesInput,
    runs: Option<usize>,
    seed: Option<u64>,
) -> Result<SimulatedFutures, String> {
    let view = futures::explore(
        &i.plan,
        &i.picks,
        runs.unwrap_or(futures::DEFAULT_RUNS),
        seed.unwrap_or(fin_plan::quickplan::SEED),
    )?;
    Ok(SimulatedFutures {
        example: i.example,
        default_runs: futures::DEFAULT_RUNS,
        default_seed: fin_plan::quickplan::SEED,
        view,
    })
}

pub fn detail(
    i: &FuturesInput,
    runs: Option<usize>,
    seed: Option<u64>,
    trial: usize,
) -> Result<FutureDetail, String> {
    futures::detail(
        &i.plan,
        &i.picks,
        runs.unwrap_or(futures::DEFAULT_RUNS),
        seed.unwrap_or(fin_plan::quickplan::SEED),
        trial,
    )
}
