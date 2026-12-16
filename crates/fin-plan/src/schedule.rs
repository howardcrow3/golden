//! "Change over time": an income or a cost that grows, shrinks or steps to a new amount in
//! chosen years. The plan works in today's dollars, so a growth rate here is growth above
//! inflation: 0 keeps pace with prices, 2% is a raise of 2% a year on top of inflation, and -3%
//! is spending that falls behind prices (travel tapering off late in retirement).
//!
//! A schedule starts from a base amount and a yearly growth rate. Each change takes effect in
//! its year, in this order: the amount is set to a new figure, then raised or cut by a one-off
//! percentage, and from the next year on the amount grows at the change's new rate. An optional
//! limit stops growth at a ceiling (or shrinking at a floor). Year 1 is the first year the
//! amount is paid, not the first year of the plan.
use fin_core::Money;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AmountChange {
    pub year: i32,
    /// From this year the amount is this (today's dollars).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_to: Option<Money>,
    /// A one-off change in this year: 0.1 is a 10% raise, -0.25 a 25% cut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    /// The yearly growth above inflation from the year after this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub growth: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Schedule {
    pub base: Money,
    /// Yearly growth above inflation from the second year on.
    pub growth: f64,
    pub changes: Vec<AmountChange>,
    /// Growth stops here: a ceiling for an amount that grows, a floor for one that shrinks.
    pub limit: Option<Money>,
}

impl Schedule {
    pub fn flat(base: Money) -> Schedule {
        Schedule {
            base,
            ..Default::default()
        }
    }

    /// Whether the amount never changes.
    pub fn is_flat(&self) -> bool {
        self.growth.abs() < 1e-12 && self.changes.is_empty()
    }

    /// The amount in each year from `first` to `last` (inclusive). Changes dated before `first`
    /// have already happened and shape the first year's amount.
    pub fn amounts(&self, first: i32, last: i32) -> Vec<(i32, Money)> {
        let mut out = Vec::new();
        if last < first {
            return out;
        }
        let mut changes: Vec<&AmountChange> = self.changes.iter().collect();
        changes.sort_by_key(|c| c.year);
        let mut amount = self.base.cents() as f64;
        let mut growth = self.growth;
        let mut next = 0usize;
        for year in first..=last {
            if year > first {
                let grown = amount * (1.0 + growth);
                amount = match self.limit.map(|l| l.cents() as f64) {
                    // A limit only stops movement toward it: past it already, the amount holds.
                    Some(l) if growth > 0.0 && amount <= l => grown.min(l),
                    Some(l) if growth < 0.0 && amount >= l => grown.max(l),
                    Some(_) => amount,
                    None => grown,
                };
            }
            while next < changes.len() && changes[next].year <= year {
                let c = changes[next];
                if let Some(s) = c.set_to {
                    amount = s.cents() as f64;
                }
                if let Some(p) = c.step {
                    amount *= 1.0 + p;
                }
                if let Some(g) = c.growth {
                    growth = g;
                }
                next += 1;
            }
            amount = amount.max(0.0);
            out.push((year, Money::from_cents(amount.round() as i64)));
        }
        out
    }
}

/// Runs of years with the same amount: (first year, last year, amount).
pub fn runs(amounts: &[(i32, Money)]) -> Vec<(i32, i32, Money)> {
    let mut out: Vec<(i32, i32, Money)> = Vec::new();
    for &(year, amount) in amounts {
        match out.last_mut() {
            Some((_, end, a)) if *a == amount && *end + 1 == year => *end = year,
            _ => out.push((year, year, amount)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(x: i64) -> Money {
        Money::from_dollars(x)
    }

    #[test]
    fn flat_amount_never_changes() {
        let s = Schedule::flat(d(50_000));
        assert!(s.is_flat());
        let a = s.amounts(2027, 2030);
        assert_eq!(a.len(), 4);
        assert!(a.iter().all(|(_, m)| *m == d(50_000)));
        assert_eq!(runs(&a), vec![(2027, 2030, d(50_000))]);
    }

    #[test]
    fn growth_compounds_from_the_second_year() {
        let s = Schedule {
            base: d(100_000),
            growth: 0.03,
            ..Default::default()
        };
        let a = s.amounts(2027, 2029);
        assert_eq!(a[0].1, d(100_000));
        assert_eq!(a[1].1, d(103_000));
        assert_eq!(a[2].1, d(106_090));
    }

    #[test]
    fn a_ceiling_levels_off_growth() {
        let s = Schedule {
            base: d(100_000),
            growth: 0.10,
            limit: Some(d(115_000)),
            ..Default::default()
        };
        let a = s.amounts(2027, 2030);
        assert_eq!(a[1].1, d(110_000));
        assert_eq!(a[2].1, d(115_000));
        assert_eq!(a[3].1, d(115_000));
    }

    #[test]
    fn a_floor_stops_spending_falling() {
        let s = Schedule {
            base: d(100_000),
            growth: -0.5,
            limit: Some(d(60_000)),
            ..Default::default()
        };
        let a = s.amounts(2027, 2029);
        assert_eq!(a[1].1, d(60_000));
        assert_eq!(a[2].1, d(60_000));
    }

    #[test]
    fn changes_set_step_and_change_growth_in_their_year() {
        let s = Schedule {
            base: d(80_000),
            growth: 0.0,
            changes: vec![
                AmountChange {
                    year: 2030,
                    growth: Some(-0.02),
                    step: Some(-0.25),
                    ..Default::default()
                },
                AmountChange {
                    year: 2028,
                    set_to: Some(d(90_000)),
                    ..Default::default()
                },
            ],
            limit: None,
        };
        let a = s.amounts(2027, 2031);
        assert_eq!(a[0].1, d(80_000));
        assert_eq!(a[1].1, d(90_000)); // 2028 set
        assert_eq!(a[2].1, d(90_000)); // 2029 holds
        assert_eq!(a[3].1, d(67_500)); // 2030: 25% cut
        assert_eq!(a[4].1, d(66_150)); // 2031: falls 2%
    }

    #[test]
    fn changes_before_the_first_year_already_apply() {
        let s = Schedule {
            base: d(10_000),
            changes: vec![AmountChange {
                year: 2020,
                set_to: Some(d(12_000)),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(s.amounts(2027, 2027), vec![(2027, d(12_000))]);
    }

    #[test]
    fn amounts_never_go_negative_and_empty_ranges_are_empty() {
        let s = Schedule {
            base: d(1_000),
            changes: vec![AmountChange {
                year: 2028,
                step: Some(-2.0),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(s.amounts(2027, 2028)[1].1, Money::ZERO);
        assert!(s.amounts(2030, 2029).is_empty());
    }

    #[test]
    fn runs_split_on_amount_changes() {
        let a = vec![(2027, d(1)), (2028, d(1)), (2029, d(2)), (2030, d(1))];
        assert_eq!(
            runs(&a),
            vec![(2027, 2028, d(1)), (2029, 2029, d(2)), (2030, 2030, d(1))]
        );
    }
}
