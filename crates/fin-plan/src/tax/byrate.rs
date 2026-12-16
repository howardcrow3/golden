//! Income by tax rate: how much of each year's income falls in each federal bracket.
//! A simple view on purpose: the standard deduction comes off first, then ordinary
//! brackets apply to the rest (2026 rules, in the plan's dollars).
use super::federal::{FederalTaxYear, FilingStatus};
use fin_core::Money;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RateSlice {
    /// 0.0 for the part the standard deduction covers.
    pub rate: f64,
    pub cents: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YearByRate {
    pub year: i32,
    pub agi_cents: i64,
    pub taxable_cents: i64,
    /// One slice per rate, lowest first (the untaxed part first), zeros included.
    pub slices: Vec<RateSlice>,
    pub tax_cents: i64,
    /// Tax as a share of AGI (0 when there is no income).
    pub effective_rate: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct YearIncome {
    pub year: i32,
    pub agi_cents: i64,
}

pub fn by_rate(t: &FederalTaxYear, fs: FilingStatus, year: i32, agi: Money) -> YearByRate {
    let agi = agi.max(Money::ZERO);
    let std = t.standard_deduction(fs);
    let taxable = (agi - std).max(Money::ZERO);
    let table = &t.brackets(fs).0;
    let mut slices = vec![RateSlice {
        rate: 0.0,
        cents: agi.min(std).cents(),
    }];
    for (i, b) in table.iter().enumerate() {
        let ceiling = table.get(i + 1).map(|n| n.floor);
        let hi = ceiling.map_or(taxable, |c| c.min(taxable));
        let amount = (hi - b.floor).max(Money::ZERO);
        slices.push(RateSlice {
            rate: b.rate,
            cents: amount.cents(),
        });
    }
    let tax = t.brackets(fs).tax(taxable);
    YearByRate {
        year,
        agi_cents: agi.cents(),
        taxable_cents: taxable.cents(),
        slices,
        tax_cents: tax.cents(),
        effective_rate: if agi > Money::ZERO {
            tax.cents() as f64 / agi.cents() as f64
        } else {
            0.0
        },
    }
}

pub fn years_by_rate(
    t: &FederalTaxYear,
    fs: FilingStatus,
    years: &[YearIncome],
) -> Vec<YearByRate> {
    years
        .iter()
        .map(|y| by_rate(t, fs, y.year, Money::from_cents(y.agi_cents)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slices_add_up_to_income_and_tax_matches_the_brackets() {
        let t = FederalTaxYear::y2026();
        for fs in FilingStatus::ALL {
            for dollars in [0, 10_000, 80_000, 250_000, 2_000_000] {
                let r = by_rate(&t, fs, 2030, Money::from_dollars(dollars));
                let total: i64 = r.slices.iter().map(|s| s.cents).sum();
                assert_eq!(
                    total,
                    Money::from_dollars(dollars).cents(),
                    "{fs:?} {dollars}"
                );
                let tax: f64 = r.slices.iter().map(|s| s.cents as f64 * s.rate).sum();
                assert!((tax - r.tax_cents as f64).abs() <= 2.0, "{fs:?} {dollars}");
                assert_eq!(r.slices.len(), t.brackets(fs).0.len() + 1);
            }
        }
    }

    #[test]
    fn income_under_the_standard_deduction_is_untaxed() {
        let t = FederalTaxYear::y2026();
        let r = by_rate(
            &t,
            FilingStatus::MarriedJoint,
            2027,
            Money::from_dollars(20_000),
        );
        assert_eq!(r.taxable_cents, 0);
        assert_eq!(r.tax_cents, 0);
        assert_eq!(r.slices[0].cents, Money::from_dollars(20_000).cents());
        assert_eq!(r.effective_rate, 0.0);
    }

    #[test]
    fn rates_rise_through_the_slices_and_negative_income_counts_as_none() {
        let t = FederalTaxYear::y2026();
        let r = by_rate(&t, FilingStatus::Single, 2026, Money::from_dollars(300_000));
        assert!(r.slices.windows(2).all(|w| w[0].rate < w[1].rate));
        assert!(r.effective_rate > 0.15 && r.effective_rate < 0.30);
        let none = by_rate(&t, FilingStatus::Single, 2026, Money::from_dollars(-5));
        assert_eq!(none.agi_cents, 0);
        let ys = years_by_rate(
            &t,
            FilingStatus::Single,
            &[
                YearIncome {
                    year: 2026,
                    agi_cents: 1,
                },
                YearIncome {
                    year: 2027,
                    agi_cents: 2,
                },
            ],
        );
        assert_eq!(
            ys.iter().map(|y| y.year).collect::<Vec<_>>(),
            vec![2026, 2027]
        );
    }
}
