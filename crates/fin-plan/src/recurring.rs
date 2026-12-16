//! Recurring purchases and replacements: costs that come back every few years (a car every 8
//! years, a roof every 20, appliances every 10). The projection works in today's dollars, so a
//! cost that keeps pace with inflation stays the same; `real_growth` is how much faster (or,
//! when negative, slower) than inflation the price rises.
use crate::projection::OneTimeCost;
use fin_core::Money;

/// The most years apart a recurring cost can be: past this it is a one-off.
pub const MAX_EVERY: i32 = 50;

#[derive(Debug, Clone, PartialEq)]
pub struct Replacement {
    pub label: String,
    /// What one purchase costs today, after any trade-in or resale of the old one.
    pub cost: Money,
    /// Years between purchases (1 is every year).
    pub every_years: i32,
    /// The year of the first purchase.
    pub first_year: i32,
    /// No purchase after this year; None means for as long as the plan runs.
    pub last_year: Option<i32>,
    /// Yearly price growth above inflation: 0.01 is 1% a year faster than prices in general.
    pub real_growth: f64,
}

/// One purchase in one year.
#[derive(Debug, Clone, PartialEq)]
pub struct Occurrence {
    pub year: i32,
    pub label: String,
    pub amount: Money,
}

impl Replacement {
    /// Each purchase from `from` to `to` (both included), priced from `from` (the plan's
    /// first year, whose prices are today's).
    pub fn occurrences(&self, from: i32, to: i32) -> Vec<Occurrence> {
        let mut out = vec![];
        if self.every_years < 1 || self.cost <= Money::ZERO {
            return out;
        }
        let end = self.last_year.map_or(to, |l| l.min(to));
        let mut year = self.first_year;
        // Purchases before the plan starts have already happened: move to the next one due.
        if year < from {
            let behind = from - year;
            year += (behind + self.every_years - 1) / self.every_years * self.every_years;
        }
        while year <= end {
            let growth = (1.0 + self.real_growth).powi(year - from);
            out.push(Occurrence {
                year,
                label: self.label.clone(),
                amount: self.cost.mul_rate(growth),
            });
            year += self.every_years;
        }
        out
    }
}

/// Every purchase of every item from `from` to `to`, in year order.
pub fn schedule(items: &[Replacement], from: i32, to: i32) -> Vec<Occurrence> {
    let mut all: Vec<Occurrence> = items.iter().flat_map(|r| r.occurrences(from, to)).collect();
    all.sort_by_key(|o| o.year);
    all
}

/// The purchases as the projection's one-off costs.
pub fn yearly_costs(items: &[Replacement], from: i32, to: i32) -> Vec<OneTimeCost> {
    schedule(items, from, to)
        .into_iter()
        .map(|o| OneTimeCost {
            year: o.year,
            amount: o.amount,
        })
        .collect()
}

/// Ready-made items a person can add with one click. Costs are typical US prices in 2026 for a
/// mid-range choice and are shown as assumptions to change.
pub struct Preset {
    pub key: &'static str,
    pub label: &'static str,
    pub cost_dollars: i64,
    pub every_years: i32,
}

pub const PRESETS: &[Preset] = &[
    Preset {
        key: "car",
        label: "Replace the car",
        cost_dollars: 35_000,
        every_years: 8,
    },
    Preset {
        key: "roof",
        label: "New roof",
        cost_dollars: 15_000,
        every_years: 20,
    },
    Preset {
        key: "hvac",
        label: "Heating and cooling system",
        cost_dollars: 12_000,
        every_years: 15,
    },
    Preset {
        key: "appliances",
        label: "Kitchen and laundry appliances",
        cost_dollars: 6_000,
        every_years: 10,
    },
    Preset {
        key: "tech",
        label: "Phones and computers",
        cost_dollars: 3_000,
        every_years: 4,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn car() -> Replacement {
        Replacement {
            label: "Car".into(),
            cost: Money::from_dollars(35_000),
            every_years: 8,
            first_year: 2028,
            last_year: None,
            real_growth: 0.0,
        }
    }

    #[test]
    fn repeats_every_n_years_until_the_plan_ends() {
        let years: Vec<i32> = car()
            .occurrences(2026, 2050)
            .iter()
            .map(|o| o.year)
            .collect();
        assert_eq!(years, vec![2028, 2036, 2044]);
        assert!(car()
            .occurrences(2026, 2050)
            .iter()
            .all(|o| o.amount == Money::from_dollars(35_000)));
    }

    #[test]
    fn stops_after_the_last_year() {
        let mut c = car();
        c.last_year = Some(2040);
        assert_eq!(c.occurrences(2026, 2080).len(), 2);
        c.last_year = Some(2027);
        assert!(c.occurrences(2026, 2080).is_empty());
    }

    #[test]
    fn a_first_year_in_the_past_moves_to_the_next_one_due() {
        let mut c = car();
        c.first_year = 2020; // bought in 2020: next in 2028
        assert_eq!(c.occurrences(2026, 2036)[0].year, 2028);
        c.first_year = 2018; // 2018 + 8 = 2026, due this year
        assert_eq!(c.occurrences(2026, 2036)[0].year, 2026);
    }

    #[test]
    fn grows_faster_than_inflation_when_asked() {
        let mut c = car();
        c.real_growth = 0.02;
        let o = c.occurrences(2026, 2040);
        assert_eq!(
            o[0].amount,
            Money::from_dollars(35_000).mul_rate(1.02f64.powi(2))
        );
        assert!(o[1].amount > o[0].amount);
    }

    #[test]
    fn nonsense_items_add_nothing() {
        let mut c = car();
        c.every_years = 0;
        assert!(c.occurrences(2026, 2080).is_empty());
        let mut c = car();
        c.cost = Money::ZERO;
        assert!(c.occurrences(2026, 2080).is_empty());
    }

    #[test]
    fn schedule_is_in_year_order_and_feeds_the_projection() {
        let roof = Replacement {
            label: "Roof".into(),
            cost: Money::from_dollars(15_000),
            every_years: 20,
            first_year: 2030,
            last_year: None,
            real_growth: 0.0,
        };
        let s = schedule(&[car(), roof.clone()], 2026, 2040);
        let years: Vec<i32> = s.iter().map(|o| o.year).collect();
        assert_eq!(years, vec![2028, 2030, 2036]);
        let costs = yearly_costs(&[car(), roof], 2026, 2040);
        assert_eq!(costs.len(), 3);
        assert_eq!(costs[1].amount, Money::from_dollars(15_000));
    }

    #[test]
    fn replacements_lower_what_is_left_at_the_end() {
        let mut input = crate::projection::fixtures::couple();
        let before = crate::projection::project_constant(&input, 0.03).final_balance();
        input
            .one_time_costs
            .extend(yearly_costs(&[car()], 2026, 2100));
        let after = crate::projection::project_constant(&input, 0.03).final_balance();
        assert!(after < before, "{after} < {before}");
    }
}
