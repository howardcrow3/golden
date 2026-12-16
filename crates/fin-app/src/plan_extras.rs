//! Glide path and tax-law what-if screens: each runs the viewed plan both ways so the person
//! sees what the choice changes before using it.
use crate::household::{GlideRow, Household, TaxLawRow};
use crate::App;
use fin_core::NaiveDate;
use fin_plan::glide::{AssetClasses, Glide, GlideYear};
use fin_plan::quickplan::{self, QuickPlanResult};
use fin_plan::tax::{FederalTaxYear, FilingStatus};
use serde::Serialize;

/// Simulated futures per side of a comparison.
pub const COMPARE_RUNS: usize = 300;

/// The headline numbers of one way of running the plan.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub success_rate: f64,
    /// Median money left at the end (today's dollars).
    pub p50_cents: i64,
    /// Money left on the average path.
    pub final_cents: i64,
    /// All taxes paid over the plan on the average path.
    pub lifetime_taxes_cents: i64,
    pub depleted_year: Option<i32>,
}

impl From<&QuickPlanResult> for Outcome {
    fn from(r: &QuickPlanResult) -> Outcome {
        Outcome {
            success_rate: r.success_rate,
            p50_cents: r.p50_cents,
            final_cents: r.years.last().map_or(0, |y| y.balance_cents),
            lifetime_taxes_cents: r.years.iter().map(|y| y.taxes_cents).sum(),
            depleted_year: r.depleted_year,
        }
    }
}

fn run(h: &Household, today: NaiveDate) -> Result<QuickPlanResult, String> {
    let plan = h.plan_input(today)?;
    quickplan::run_plan(&plan, &h.picks, COMPARE_RUNS)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GlideView {
    /// The saved glide path, or the standard one when none was entered.
    pub glide: GlideRow,
    /// Nothing was entered: the path shown is Golden's default assumption.
    pub assumed: bool,
    /// The asset-class figures behind the path (assumptions).
    pub classes: AssetClasses,
    /// The plan's own return assumption (a 60/40 mix) and volatility.
    pub plan_return: f64,
    pub plan_volatility: f64,
    pub years: Vec<GlideYear>,
    /// The plan with a fixed 60/40 mix, and with this glide path.
    pub fixed: Outcome,
    pub glided: Outcome,
    /// The plan still shows the example household.
    pub example: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaxYear {
    pub year: i32,
    pub today_law_cents: i64,
    pub changed_law_cents: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaxLawView {
    /// The saved change, or the default what-if ("Rates 10% higher" from 2030).
    pub tax_law: TaxLawRow,
    pub assumed: bool,
    pub presets: Vec<fin_plan::taxlaw::Preset>,
    /// Federal rates for the plan's filing status today and under the change.
    pub today_rates: Vec<f64>,
    pub changed_rates: Vec<f64>,
    pub today_law: Outcome,
    pub changed_law: Outcome,
    /// Taxes each year both ways, on the average path.
    pub years: Vec<TaxYear>,
    pub example: bool,
}

/// Compare the plan with a fixed mix and with `glide` (the saved one, else the default).
pub fn glide_view(
    h: &Household,
    glide: Option<GlideRow>,
    today: NaiveDate,
    example: bool,
) -> Result<GlideView, String> {
    let assumed = glide.is_none() && h.glide.is_none();
    let row = glide
        .or_else(|| h.glide.clone())
        .unwrap_or_else(|| h.default_glide());
    row.path().check()?;
    let mut fixed = h.clone();
    fixed.glide = None;
    let mut glided = h.clone();
    glided.glide = Some(GlideRow {
        on: true,
        ..row.clone()
    });
    let a = run(&fixed, today)?;
    let b = run(&glided, today)?;
    let mut g = Glide::new(row.path());
    g.ref_return = a.real_return;
    g.ref_volatility = a.volatility;
    let age = h.age_on(today)?;
    Ok(GlideView {
        glide: row,
        assumed,
        classes: g.classes,
        plan_return: a.real_return,
        plan_volatility: a.volatility,
        years: fin_plan::glide::timeline(&g, fin_core::Datelike::year(&today), age, a.horizon_age),
        fixed: (&a).into(),
        glided: (&b).into(),
        example,
    })
}

/// Run the plan under today's tax law and under `law` (the saved change, else the default).
pub fn tax_law_view(
    h: &Household,
    law: Option<TaxLawRow>,
    today: NaiveDate,
    example: bool,
) -> Result<TaxLawView, String> {
    let assumed = law.is_none() && h.tax_law.is_none();
    let row = law
        .or_else(|| h.tax_law.clone())
        .or_else(|| TaxLawRow::from_preset("higher", false))
        .ok_or("No tax change to compare.")?;
    let changed = row.law();
    changed.check()?;
    let mut now = h.clone();
    now.tax_law = None;
    let mut then = h.clone();
    then.tax_law = Some(TaxLawRow {
        on: true,
        ..row.clone()
    });
    let a = run(&now, today)?;
    let b = run(&then, today)?;
    let filing: FilingStatus = serde_json::from_value(serde_json::Value::String(h.filing.clone()))
        .map_err(|_| "Choose a filing status.".to_string())?;
    let fed = FederalTaxYear::y2026();
    let today_rates = fed.brackets(filing).0.iter().map(|b| b.rate).collect();
    let changed_rates = fin_plan::taxlaw::rates(&changed, &fed, filing);
    let years = a
        .years
        .iter()
        .zip(&b.years)
        .map(|(x, y)| TaxYear {
            year: x.year,
            today_law_cents: x.taxes_cents,
            changed_law_cents: y.taxes_cents,
        })
        .collect();
    Ok(TaxLawView {
        tax_law: row,
        assumed,
        presets: fin_plan::taxlaw::presets(),
        today_rates,
        changed_rates,
        today_law: (&a).into(),
        changed_law: (&b).into(),
        years,
        example,
    })
}

impl App {
    /// The glide path screen for the plan being viewed. `glide` previews an unsaved edit.
    pub fn glide_path(&self, glide: Option<GlideRow>) -> Result<GlideView, String> {
        let today = (self.clock)();
        let h = self.viewed_household()?;
        glide_view(&h, glide, today, !self.household_is_saved()?)
    }

    /// The tax-law what-if for the plan being viewed. `law` previews an unsaved edit.
    pub fn tax_law(&self, law: Option<TaxLawRow>) -> Result<TaxLawView, String> {
        let today = (self.clock)();
        let h = self.viewed_household()?;
        tax_law_view(&h, law, today, !self.household_is_saved()?)
    }

    /// Save (or clear, with None) the glide path in the plan being viewed.
    pub fn save_glide_path(&self, glide: Option<GlideRow>) -> Result<(), String> {
        if let Some(g) = &glide {
            g.path().check()?;
        }
        let mut h = self.viewed_household()?;
        h.glide = glide;
        self.save_viewed_household(&h)
    }

    /// Save (or clear) the tax-law change in the plan being viewed.
    pub fn save_tax_law(&self, law: Option<TaxLawRow>) -> Result<(), String> {
        if let Some(l) = &law {
            l.law().check()?;
        }
        let mut h = self.viewed_household()?;
        h.tax_law = law;
        self.save_viewed_household(&h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 16).unwrap()
    }

    #[test]
    fn glide_view_works_with_the_example_household() {
        let h = Household::sample();
        let v = glide_view(&h, None, today(), true).unwrap();
        assert!(v.assumed);
        assert_eq!(v.glide.start_stock_bp, 9000);
        assert_eq!(v.glide.end_stock_bp, 4000);
        assert!(!v.years.is_empty());
        assert!(v.years.first().unwrap().stock_share >= v.years.last().unwrap().stock_share);
        assert!((0.0..=1.0).contains(&v.glided.success_rate));
    }

    #[test]
    fn tax_view_shows_higher_taxes_under_higher_rates() {
        let h = Household::sample();
        let v = tax_law_view(&h, None, today(), true).unwrap();
        assert!(v.assumed);
        assert_eq!(v.tax_law.preset, "higher");
        assert!(v.changed_law.lifetime_taxes_cents > v.today_law.lifetime_taxes_cents);
        let y2029 = v.years.iter().find(|y| y.year == 2029).unwrap();
        assert_eq!(y2029.today_law_cents, y2029.changed_law_cents);
        assert!(v.changed_rates[2] > v.today_rates[2]);
    }

    #[test]
    fn pre_2018_preview_uses_old_rates() {
        let h = Household::sample();
        let row = TaxLawRow::from_preset("pre2018", false).unwrap();
        let v = tax_law_view(&h, Some(row), today(), true).unwrap();
        assert!(!v.assumed);
        assert_eq!(v.changed_rates[1], 0.15);
    }
}
