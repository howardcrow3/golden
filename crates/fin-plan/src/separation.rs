//! A separation or divorce: the plan carries on for one person from the year it happens.
//!
//! From the separation year:
//! - the partner's wages, pensions and Social Security leave the plan (their records stay in
//!   Golden; only the forecast changes);
//! - every account is divided: you keep `keep` of each (half by default, the usual starting
//!   point in community-property states and a common outcome elsewhere), and the pre-tax money
//!   you keep is yours alone for required distributions;
//! - filing status is single, or head of household while a dependent child lives with you,
//!   for the whole year (marital status is set on December 31, IRS Publication 501);
//! - everyday spending becomes a share of what the couple spent (71% by default: one person
//!   needs about 1/sqrt(2) of what two need, the OECD square-root equivalence scale).
//!
//! Alimony and child support are cash only: for divorces after 2018 alimony is neither
//! deductible nor taxable income (TCJA, IRS Publication 504), and child support never is. The
//! app adds them as yearly costs (if you pay) or untaxed money in (if you receive), with any
//! one-off legal, mediation or moving costs.
use crate::tax::FilingStatus;

/// The default assumptions, shown as such and changeable.
pub const DEFAULT_KEEP: f64 = 0.5;
pub const DEFAULT_SPENDING_SHARE: f64 = 0.71;

#[derive(Debug, Clone, PartialEq)]
pub struct Separation {
    /// Index into `PlanInput::people` of the partner who leaves the plan (never the first person).
    pub partner: usize,
    /// The year of the separation (the plan is for one person from January of that year).
    pub year: i32,
    /// Your share of the accounts (0.5 is half).
    pub keep: f64,
    /// Share of the couple's spending you spend afterward.
    pub spending_share: f64,
    /// The last year a dependent child lives with you (head of household); None for none.
    pub dependent_until: Option<i32>,
}

impl Separation {
    /// Whether `year` is on or after the separation.
    pub fn after(&self, year: i32) -> bool {
        year >= self.year
    }

    /// Whether `person` has left the plan by `year`.
    pub fn gone(&self, person: usize, year: i32) -> bool {
        person == self.partner && self.after(year)
    }

    /// The filing status for `year`, given the couple's status.
    pub fn filing(&self, couple: FilingStatus, year: i32) -> FilingStatus {
        if !self.after(year) {
            return couple;
        }
        if self.dependent_until.is_some_and(|y| y >= year) {
            FilingStatus::HeadOfHousehold
        } else {
            FilingStatus::Single
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sep() -> Separation {
        Separation {
            partner: 1,
            year: 2030,
            keep: DEFAULT_KEEP,
            spending_share: DEFAULT_SPENDING_SHARE,
            dependent_until: Some(2035),
        }
    }

    #[test]
    fn the_partner_leaves_from_the_separation_year() {
        let s = sep();
        assert!(!s.gone(1, 2029));
        assert!(s.gone(1, 2030));
        assert!(!s.gone(0, 2040));
    }

    #[test]
    fn filing_is_head_of_household_while_a_child_is_at_home_then_single() {
        let s = sep();
        assert_eq!(
            s.filing(FilingStatus::MarriedJoint, 2029),
            FilingStatus::MarriedJoint
        );
        assert_eq!(
            s.filing(FilingStatus::MarriedJoint, 2030),
            FilingStatus::HeadOfHousehold
        );
        assert_eq!(
            s.filing(FilingStatus::MarriedJoint, 2036),
            FilingStatus::Single
        );
    }
}
