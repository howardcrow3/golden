//! Withholding check: is enough tax being taken out of paychecks?
//!
//! Each paystub applied to the plan records what that job withholds per year. This compares the
//! total with an estimate of the year's tax on the household's taxable pay (gross minus
//! pre-tax retirement and HSA saving), so a person can fix a W-4 before April instead of after. It
//! checks every ongoing income source; if any lacks a paystub it says which, rather than
//! guessing. It looks at wages only, so other income (interest, gains) is not in the estimate.
use crate::household::StreamRow;
use crate::schedule_c::{active_in, is_wages};
use crate::App;
use chrono::Datelike;
use fin_plan::estimate::{estimate, TaxRequest};
use serde::{Deserialize, Serialize};

const KEY: &str = "withholding";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Withheld {
    label: String,
    person: usize,
    federal_cents: i64,
    state_cents: i64,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Gap {
    pub estimated_cents: i64,
    pub withheld_cents: i64,
    /// Withheld minus estimated: positive means a refund, negative means a bill.
    pub difference_cents: i64,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WithholdingCheck {
    pub taxable_wages_cents: i64,
    pub federal: Gap,
    pub state: Gap,
    /// Income sources with no paystub on file, so the check can't be trusted yet.
    pub missing: Vec<String>,
    pub state_is_estimate: bool,
}

pub(crate) fn record(
    app: &App,
    label: &str,
    person: usize,
    fed: i64,
    state: i64,
) -> Result<(), String> {
    let mut all = load(app)?;
    let w = Withheld {
        label: label.into(),
        person,
        federal_cents: fed,
        state_cents: state,
    };
    match all
        .iter_mut()
        .find(|x| x.person == person && x.label == label)
    {
        Some(e) => *e = w,
        None => all.push(w),
    }
    let json = serde_json::to_string(&all).map_err(|e| e.to_string())?;
    app.db().set_setting(KEY, &json).map_err(|e| e.to_string())
}

fn load(app: &App) -> Result<Vec<Withheld>, String> {
    match app.db().get_setting(KEY).map_err(|e| e.to_string())? {
        Some(s) => {
            serde_json::from_str(&s).map_err(|e| format!("saved withholding is unreadable: {e}"))
        }
        None => Ok(vec![]),
    }
}

impl App {
    /// The check for this calendar year's pay.
    pub fn withholding_check(&self) -> Result<WithholdingCheck, String> {
        self.withholding_check_for((self.clock)().year())
    }

    /// The check for the pay of `year`: every job running that year, the same streams the
    /// quarterly estimate counts as wages.
    pub fn withholding_check_for(&self, year: i32) -> Result<WithholdingCheck, String> {
        let h = self.household()?;
        let recorded = load(self)?;
        // Pay from a job only: one-time amounts (a bonus) have their own withholding rules,
        // and pensions, rent and business income come with no paystub.
        let one_time = |s: &&StreamRow| s.start_year.is_some() && s.start_year == s.end_year;
        let jobs: Vec<_> = h
            .streams
            .iter()
            .filter(|s| active_in(s, year) && is_wages(s))
            .filter(|s| !one_time(s))
            .collect();
        let wages: i64 = jobs
            .iter()
            .map(|s| (s.annual_cents - s.contribution_cents - s.hsa_cents).max(0))
            .sum();
        let mut missing = vec![];
        let (mut fed, mut state) = (0i64, 0i64);
        for s in &jobs {
            match recorded
                .iter()
                .find(|r| r.person == s.person && r.label == s.label)
            {
                Some(r) => {
                    fed += r.federal_cents;
                    state += r.state_cents;
                }
                None => missing.push(s.label.clone()),
            }
        }
        // Your mortgages' interest, PMI and property tax itemize when they beat the standard
        // deduction.
        let home = self.mortgage_tax_year().unwrap_or_default();
        let est = estimate(&TaxRequest {
            mortgage_interest_cents: home.deductible_interest_cents,
            pmi_cents: home.pmi_cents,
            property_tax_cents: home.property_tax_cents,
            other_itemized_cents: 0,
            wages_cents: wages,
            filing: serde_json::from_value(serde_json::Value::String(h.filing.clone()))
                .map_err(|_| "Choose a filing status.".to_string())?,
            state: h.state.clone(),
            short_term_gains_cents: 0,
            long_term_gains_cents: 0,
        })?;
        let gap = |estimated: i64, withheld: i64| Gap {
            estimated_cents: estimated,
            withheld_cents: withheld,
            difference_cents: withheld - estimated,
        };
        Ok(WithholdingCheck {
            taxable_wages_cents: wages,
            federal: gap(est.federal_cents, fed),
            state: gap(est.state_cents, state),
            missing,
            state_is_estimate: est.state_is_estimate,
        })
    }
}
