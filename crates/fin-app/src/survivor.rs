//! The Surviving partner view: the plan with both partners, and with each partner dying at the
//! chosen age, side by side, plus the life insurance that would keep the survivor's plan whole.
//! Works before anything is entered: missing settings use the labelled defaults of
//! `fin_plan::survivor`, and a household with one adult gets an assumed partner of the same age
//! with no income of their own.
use crate::household::{Household, PersonRow, SurvivorRow};
use crate::App;
use chrono::{Datelike, NaiveDate};
use fin_core::Money;
use fin_plan::projection::{project_constant, PlanInput};
use fin_plan::quickplan;
use serde::Serialize;

/// Simulated futures per case: three cases run, so fewer than the main plan.
const RUNS: usize = 300;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SurvivorYear {
    pub year: i32,
    /// The age of whoever is alive and planning: the survivor after the death.
    pub age: i32,
    pub social_security_cents: i64,
    pub spending_cents: i64,
    pub taxes_cents: i64,
    pub balance_cents: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SurvivorCase {
    /// "both", or "dies-0" / "dies-1" for the person who dies.
    pub key: String,
    pub label: String,
    /// Index of the partner who dies, if any.
    pub dies: Option<usize>,
    pub death_year: Option<i32>,
    pub death_age: Option<i32>,
    pub survivor: Option<String>,
    pub success_rate: f64,
    pub depleted_year: Option<i32>,
    /// Median balance at the end of the plan.
    pub final_cents: i64,
    /// The first full year after the death (or next year for "both"): what the household has.
    pub social_security_after_cents: i64,
    pub spending_after_cents: i64,
    pub taxes_after_cents: i64,
    /// "single", "married_joint", "head_of_household"... in that year.
    pub filing_after: String,
    /// Life insurance (on top of any already entered) that would keep the money lasting at the
    /// expected return; zero when none is needed.
    pub insurance_needed_cents: i64,
    pub years: Vec<SurvivorYear>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SurvivorOutlook {
    /// The settings in use, defaults filled in.
    pub settings: SurvivorRow,
    /// Which settings are Golden's assumptions rather than the person's own.
    pub assumed: Vec<String>,
    /// No second adult was entered: a partner of the same age with no income is assumed.
    pub assumed_partner: bool,
    /// The two partners' names, in household order.
    pub partners: Vec<String>,
    /// Whether the plan being viewed already counts the death.
    pub in_plan: bool,
    pub cases: Vec<SurvivorCase>,
}

fn filing_name(f: fin_plan::tax::FilingStatus) -> String {
    serde_json::to_value(f)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// The household as the view plans it: two adults, survivor settings filled in.
fn with_partner(h: &Household) -> (Household, bool) {
    let mut h = h.clone();
    let adults = h.people.len();
    let assumed = adults < 2;
    if assumed {
        if let Some(first) = h.people.first().cloned() {
            h.people.push(PersonRow {
                id: String::new(),
                name: "Your partner (assumed)".into(),
                birth_date: first.birth_date,
                retire_age: first.retire_age,
                ss_annual_cents: 0,
                relationship: Some("spouse".into()),
            });
        }
    }
    (h, assumed)
}

/// The settings with every default filled in, and the names of those that were defaults.
pub fn effective(row: Option<&SurvivorRow>) -> (SurvivorRow, Vec<String>) {
    let row = row.cloned().unwrap_or_default();
    let mut assumed = vec![];
    if row.death_age.is_none() {
        assumed.push("deathAge".into());
    }
    if row.spending_bp.is_none() {
        assumed.push("spendingBp".into());
    }
    if row.pension_bp.is_none() {
        assumed.push("pensionBp".into());
    }
    if row.final_cents.is_none() {
        assumed.push("finalCents".into());
    }
    let filled = SurvivorRow {
        death_age: Some(row.death_age_or_default()),
        spending_bp: Some(
            row.spending_bp
                .unwrap_or((fin_plan::survivor::DEFAULT_SPENDING_SHARE * 10_000.0).round() as i32),
        ),
        pension_bp: Some(
            row.pension_bp
                .unwrap_or((fin_plan::survivor::DEFAULT_PENSION_SHARE * 10_000.0).round() as i32),
        ),
        final_cents: Some(
            row.final_cents
                .unwrap_or(fin_plan::survivor::DEFAULT_FINAL_COSTS.cents()),
        ),
        ..row
    };
    (filled, assumed)
}

/// The smallest extra tax-free sum at death that keeps the plan from running out at a steady
/// `real_return`, to the nearest $1,000 (capped at $10 million).
fn insurance_needed(plan: &PlanInput, real_return: f64) -> Money {
    if project_constant(plan, real_return).succeeded() {
        return Money::ZERO;
    }
    let with = |extra: i64| {
        let mut p = plan.clone();
        if let Some(s) = p.survivor.as_mut() {
            s.insurance += Money::from_dollars(extra);
        }
        project_constant(&p, real_return).succeeded()
    };
    let (mut lo, mut hi) = (0i64, 10_000_000i64);
    if !with(hi) {
        return Money::from_dollars(hi);
    }
    while hi - lo > 1_000 {
        let mid = (lo + hi) / 2;
        if with(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Money::from_dollars((hi + 999) / 1_000 * 1_000)
}

/// Build the outlook for a household as of `today`.
pub fn outlook(
    base: &Household,
    picks: &fin_plan::params::Picks,
    today: NaiveDate,
) -> Result<SurvivorOutlook, String> {
    let (mut h, assumed_partner) = with_partner(base);
    let (settings, assumed) = effective(base.survivor.as_ref());
    let in_plan = base.survivor.as_ref().is_some_and(|s| s.on) && !assumed_partner;
    let mut cases = vec![];
    let partners: Vec<String> = h.people.iter().take(2).map(|p| p.name.clone()).collect();
    let mut variants: Vec<Option<usize>> = vec![None];
    variants.extend((0..partners.len()).map(Some));
    for dies in variants {
        h.survivor = dies.map(|k| SurvivorRow {
            on: true,
            person: k,
            ..settings.clone()
        });
        let plan = h.plan_input(today)?;
        let r = quickplan::run_plan(&plan, picks, RUNS)?;
        let sv = plan.survivor.clone();
        let survivor_idx = dies.map(|k| if k == 0 { 1 } else { 0 });
        let ages: Vec<i32> = r
            .years
            .iter()
            .map(|y| match (&sv, survivor_idx) {
                (Some(s), Some(k)) if y.year > s.death_year => {
                    y.year - plan.people[k].birth_date.year()
                }
                _ => y.age,
            })
            .collect();
        let after_year = sv.as_ref().map_or(today.year() + 1, |s| s.death_year + 1);
        let after = r
            .years
            .iter()
            .find(|y| y.year == after_year)
            .or(r.years.last());
        let filing_after = sv
            .as_ref()
            .map_or(plan.filing, |s| s.filing(plan.filing, after_year));
        let insurance = match &sv {
            Some(_) => insurance_needed(&plan, r.real_return),
            None => Money::ZERO,
        };
        let label = match dies {
            None => "Both partners".to_string(),
            Some(k) => format!(
                "If {} dies at {}",
                partners[k],
                settings.death_age_or_default()
            ),
        };
        cases.push(SurvivorCase {
            key: dies.map_or("both".into(), |k| format!("dies-{k}")),
            label,
            dies,
            death_year: sv.as_ref().map(|s| s.death_year),
            death_age: dies.map(|_| settings.death_age_or_default()),
            survivor: survivor_idx.map(|k| partners[k].clone()),
            success_rate: r.success_rate,
            depleted_year: r.depleted_year,
            final_cents: r.p50_cents,
            social_security_after_cents: after.map_or(0, |y| y.social_security_cents),
            spending_after_cents: after.map_or(0, |y| y.spending_cents),
            taxes_after_cents: after.map_or(0, |y| y.taxes_cents),
            filing_after: filing_name(filing_after),
            insurance_needed_cents: insurance.cents(),
            years: r
                .years
                .iter()
                .zip(ages)
                .map(|(y, age)| SurvivorYear {
                    year: y.year,
                    age,
                    social_security_cents: y.social_security_cents,
                    spending_cents: y.spending_cents,
                    taxes_cents: y.taxes_cents,
                    balance_cents: y.p50_cents,
                })
                .collect(),
        });
    }
    Ok(SurvivorOutlook {
        settings,
        assumed,
        assumed_partner,
        partners,
        in_plan,
        cases,
    })
}

impl App {
    /// The Surviving partner view for the plan being viewed.
    pub fn survivor_outlook(&self) -> Result<SurvivorOutlook, String> {
        let h = self.viewed_household()?;
        let picks = h.picks.clone();
        outlook(&h, &picks, (self.clock)())
    }

    /// Save the survivor settings (and whether this plan counts the death) in the plan being
    /// viewed. None clears them back to the defaults.
    pub fn save_survivor(&self, row: Option<SurvivorRow>) -> Result<SurvivorOutlook, String> {
        let mut h = self.viewed_household()?;
        h.survivor = row;
        self.save_viewed_household(&h)?;
        self.survivor_outlook()
    }
}
