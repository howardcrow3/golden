//! A future change in federal income tax law, to run the plan both ways.
//!
//! The 2025 law (OBBBA) made the 2018 rates and the larger standard deduction permanent, so no
//! change is scheduled. These scenarios are what-ifs: Congress raising every rate, or going back
//! to rates like those before 2018.
use crate::tax::{FederalTaxYear, FilingStatus};
use serde::{Deserialize, Serialize};

/// The federal rates before 2018, matched to today's seven brackets in order.
pub const PRE_2018_RATES: [f64; 7] = [0.10, 0.15, 0.25, 0.28, 0.33, 0.35, 0.396];

/// A change to federal income tax from `from_year` on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxLaw {
    pub from_year: i32,
    /// Every bracket's rate moves by this share of itself: 0.10 makes 22% into 24.2%.
    #[serde(default)]
    pub rate_change: f64,
    /// Use the rates before 2018 (10, 15, 25, 28, 33, 35, 39.6) in today's brackets.
    #[serde(default)]
    pub pre_2018_rates: bool,
    /// The standard deduction moves by this share: -0.15 is 15% smaller.
    #[serde(default)]
    pub deduction_change: f64,
}

impl TaxLaw {
    pub fn applies(&self, year: i32) -> bool {
        year >= self.from_year
    }

    pub fn check(&self) -> Result<(), String> {
        if !(-0.5..=1.0).contains(&self.rate_change) {
            return Err("Rate change should be between -50% and +100%.".into());
        }
        if !(-0.9..=1.0).contains(&self.deduction_change) {
            return Err("Standard deduction change should be between -90% and +100%.".into());
        }
        if !(2000..=2200).contains(&self.from_year) {
            return Err("Pick a year for the tax change.".into());
        }
        Ok(())
    }

    /// The federal rules for a year under this law.
    pub fn apply(&self, base: &FederalTaxYear) -> FederalTaxYear {
        base.with_change(|_, i, rate| {
            let r = if self.pre_2018_rates {
                PRE_2018_RATES.get(i).copied().unwrap_or(rate)
            } else {
                rate
            };
            (r * (1.0 + self.rate_change)).clamp(0.0, 0.95)
        })
        .with_deduction_scale(1.0 + self.deduction_change)
    }
}

/// A ready-made tax change to start from.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub key: &'static str,
    pub label: &'static str,
    pub detail: &'static str,
    pub law: TaxLaw,
}

/// The default year a what-if change starts.
pub const DEFAULT_FROM_YEAR: i32 = 2030;

pub fn presets() -> Vec<Preset> {
    vec![
        Preset {
            key: "higher",
            label: "Rates 10% higher",
            detail: "Every federal bracket's rate is a tenth higher (22% becomes 24.2%) from 2030.",
            law: TaxLaw {
                from_year: DEFAULT_FROM_YEAR,
                rate_change: 0.10,
                pre_2018_rates: false,
                deduction_change: 0.0,
            },
        },
        Preset {
            key: "pre2018",
            label: "Back to pre-2018 rates",
            detail: "Rates of 10, 15, 25, 28, 33, 35 and 39.6% and a smaller standard deduction \
                     (about 15% less once personal exemptions return) from 2030, like the 2017 \
                     tax cuts expiring. An approximation: today's bracket widths are kept.",
            law: TaxLaw {
                from_year: DEFAULT_FROM_YEAR,
                rate_change: 0.0,
                pre_2018_rates: true,
                deduction_change: -0.15,
            },
        },
        Preset {
            key: "lower",
            label: "Rates 10% lower",
            detail: "Every federal bracket's rate is a tenth lower from 2030.",
            law: TaxLaw {
                from_year: DEFAULT_FROM_YEAR,
                rate_change: -0.10,
                pre_2018_rates: false,
                deduction_change: 0.0,
            },
        },
    ]
}

pub fn preset(key: &str) -> Option<TaxLaw> {
    presets().into_iter().find(|p| p.key == key).map(|p| p.law)
}

/// The rates a law gives a filing status, for showing beside today's.
pub fn rates(law: &TaxLaw, base: &FederalTaxYear, fs: FilingStatus) -> Vec<f64> {
    law.apply(base)
        .brackets(fs)
        .0
        .iter()
        .map(|b| b.rate)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tax::FederalInput;
    use fin_core::Money;

    fn tax(f: &FederalTaxYear, income: i64) -> Money {
        f.income_tax(
            FilingStatus::MarriedJoint,
            FederalInput {
                ordinary_income: Money::from_dollars(income),
                ..Default::default()
            },
        )
        .income_tax
    }

    #[test]
    fn higher_rates_raise_tax_by_about_a_tenth() {
        let base = FederalTaxYear::y2026();
        let law = preset("higher").unwrap();
        let now = tax(&base, 150_000);
        let then = tax(&law.apply(&base), 150_000);
        let ratio = then.cents() as f64 / now.cents() as f64;
        assert!((ratio - 1.1).abs() < 0.001, "{ratio}");
    }

    #[test]
    fn pre_2018_rates_cost_more_than_today() {
        let base = FederalTaxYear::y2026();
        let law = preset("pre2018").unwrap();
        let changed = law.apply(&base);
        let r = rates(&law, &base, FilingStatus::Single);
        assert_eq!(r, PRE_2018_RATES.to_vec());
        assert!(tax(&changed, 120_000) > tax(&base, 120_000));
        assert!(
            changed.standard_deduction(FilingStatus::MarriedJoint)
                < base.standard_deduction(FilingStatus::MarriedJoint)
        );
    }

    #[test]
    fn lower_rates_cut_tax() {
        let base = FederalTaxYear::y2026();
        let law = preset("lower").unwrap();
        assert!(tax(&law.apply(&base), 150_000) < tax(&base, 150_000));
    }

    #[test]
    fn applies_from_its_year() {
        let law = preset("higher").unwrap();
        assert!(!law.applies(2029));
        assert!(law.applies(2030));
    }

    #[test]
    fn checks_reject_wild_changes() {
        let mut law = preset("higher").unwrap();
        assert!(law.check().is_ok());
        law.rate_change = 3.0;
        assert!(law.check().is_err());
    }
}
