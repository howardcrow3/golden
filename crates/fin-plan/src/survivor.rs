//! The surviving partner: what changes when one partner dies.
//!
//! From the year after the death (the year of death itself is planned as usual, as a married
//! couple may file jointly for it):
//! - filing status: qualifying surviving spouse (joint rates) for the two years after the death
//!   while a dependent child lives at home, then head of household while one does, else single;
//! - Social Security: the survivor keeps the larger of their own benefit and a survivor benefit
//!   based on the partner's record (SSA rules: 71.5% at 60 rising to 100% at the survivor's full
//!   retirement age; the partner's delayed credits count; if the partner claimed early the
//!   survivor still gets at least 82.5% of the partner's full benefit);
//! - the partner's wages and self-employment stop, their pensions continue at the survivor
//!   share chosen when the pension started, and other income (rent) continues;
//! - spending falls to a share of what the couple spent;
//! - the partner's retirement accounts roll over to the survivor (one owner for required
//!   distributions), and the partner's half of the taxable account gets a stepped-up basis.
//!
//! In the year of death the plan pays final expenses and receives any life insurance (tax free).
//! Sources: https://www.ssa.gov/benefits/survivors/ifyou.html,
//! https://www.ssa.gov/benefits/survivors/survivorchartred.html,
//! https://www.irs.gov/publications/p501 (qualifying surviving spouse).
use crate::ss::{claim_factor, fra_months};
use crate::tax::FilingStatus;
use fin_core::Money;

/// The default assumptions, shown as such and changeable: death at 85, the survivor spends
/// 70% of what the couple spent, pensions pay a 50% survivor benefit, and $15,000 of final
/// expenses (funeral, burial, settling the estate).
pub const DEFAULT_DEATH_AGE: i32 = 85;
pub const DEFAULT_SPENDING_SHARE: f64 = 0.70;
pub const DEFAULT_PENSION_SHARE: f64 = 0.50;
pub const DEFAULT_FINAL_COSTS: Money = Money::from_dollars(15_000);

#[derive(Debug, Clone, PartialEq)]
pub struct Survivor {
    /// Index into `PlanInput::people` of the partner who dies.
    pub deceased: usize,
    /// The year they die; the survivor's plan starts the year after.
    pub death_year: i32,
    /// Share of the couple's spending the survivor keeps (0.7 is 70%).
    pub spending_share: f64,
    /// Share of the partner's pensions that continues to the survivor (0.5 is a 50% joint and
    /// survivor pension; 0 is a single-life pension).
    pub pension_share: f64,
    /// Funeral and estate costs, paid in the year of death.
    pub final_costs: Money,
    /// Life insurance paid out in the year of death (tax free).
    pub insurance: Money,
    /// The last year a dependent child lives at home (for the qualifying surviving spouse and
    /// head of household statuses); None for no children at home.
    pub dependent_until: Option<i32>,
}

impl Survivor {
    /// Whether `person` has died by `year` (alive through the year of death).
    pub fn gone(&self, person: usize, year: i32) -> bool {
        person == self.deceased && year > self.death_year
    }

    /// Whether `year` is in the survivor's part of the plan.
    pub fn after(&self, year: i32) -> bool {
        year > self.death_year
    }

    /// The filing status for `year`, given the couple's status.
    pub fn filing(&self, couple: FilingStatus, year: i32) -> FilingStatus {
        if !self.after(year) {
            return couple;
        }
        let married = matches!(
            couple,
            FilingStatus::MarriedJoint | FilingStatus::MarriedSeparate
        );
        let child = self.dependent_until.is_some_and(|y| y >= year);
        if !married {
            return if child {
                FilingStatus::HeadOfHousehold
            } else {
                couple
            };
        }
        if child && year <= self.death_year + 2 {
            // Qualifying surviving spouse: joint brackets and standard deduction.
            FilingStatus::MarriedJoint
        } else if child {
            FilingStatus::HeadOfHousehold
        } else {
            FilingStatus::Single
        }
    }
}

/// The yearly survivor benefit (today's dollars) on a partner's record.
///
/// `pia` is the partner's benefit at their full retirement age; they were born in `birth_year`,
/// planned to claim at `claim_age` and died at `age_at_death`. The survivor, born in
/// `survivor_birth_year`, starts the benefit at `start_age` (60 at the earliest).
pub fn survivor_benefit(
    pia: Money,
    birth_year: i32,
    claim_age: i32,
    age_at_death: i32,
    survivor_birth_year: i32,
    start_age: i32,
) -> Money {
    let full = pia;
    let fra = fra_months(birth_year);
    // What the partner was paid, or would have been: delayed credits earned up to death count.
    let base = if age_at_death >= claim_age {
        let paid = full.mul_rate(claim_factor(birth_year, claim_age * 12));
        if paid < full {
            // Widow's limit: at least 82.5% of the full benefit.
            paid.max(full.mul_rate(0.825))
        } else {
            paid
        }
    } else if age_at_death * 12 > fra {
        full.mul_rate(claim_factor(birth_year, age_at_death.min(70) * 12))
    } else {
        full
    };
    base.mul_rate(survivor_factor(survivor_birth_year, start_age))
}

/// The share of a survivor benefit paid when the survivor starts it at `start_age`: 71.5% at 60,
/// rising evenly to 100% at full retirement age (and no more after it).
pub fn survivor_factor(survivor_birth_year: i32, start_age: i32) -> f64 {
    // The survivor full retirement age runs two years behind the retirement table; for the
    // people Golden plans for (born 1962 or later) it is 67.
    let fra = fra_months(survivor_birth_year - 2);
    let start = (start_age.max(60) * 12).min(fra);
    let span = (fra - 60 * 12) as f64;
    if span <= 0.0 {
        return 1.0;
    }
    0.715 + 0.285 * (start - 60 * 12) as f64 / span
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sv() -> Survivor {
        Survivor {
            deceased: 0,
            death_year: 2050,
            spending_share: 0.7,
            pension_share: 0.5,
            final_costs: DEFAULT_FINAL_COSTS,
            insurance: Money::ZERO,
            dependent_until: None,
        }
    }

    #[test]
    fn filing_status_after_a_death() {
        let s = sv();
        let mfj = FilingStatus::MarriedJoint;
        assert_eq!(s.filing(mfj, 2050), mfj, "joint for the year of death");
        assert_eq!(s.filing(mfj, 2051), FilingStatus::Single);
        let mut s = sv();
        s.dependent_until = Some(2056);
        assert_eq!(s.filing(mfj, 2052), mfj, "qualifying surviving spouse");
        assert_eq!(s.filing(mfj, 2053), FilingStatus::HeadOfHousehold);
        assert_eq!(s.filing(mfj, 2057), FilingStatus::Single);
        // Unmarried partners keep their own status, or head of household with a child.
        assert_eq!(
            s.filing(FilingStatus::Single, 2051),
            FilingStatus::HeadOfHousehold
        );
        assert_eq!(
            sv().filing(FilingStatus::Single, 2051),
            FilingStatus::Single
        );
    }

    #[test]
    fn who_has_died_when() {
        let s = sv();
        assert!(!s.gone(0, 2050));
        assert!(s.gone(0, 2051));
        assert!(!s.gone(1, 2051));
    }

    #[test]
    fn survivor_reduction_follows_ssa() {
        assert!((survivor_factor(1970, 60) - 0.715).abs() < 1e-9);
        assert!((survivor_factor(1970, 67) - 1.0).abs() < 1e-9);
        assert!((survivor_factor(1970, 72) - 1.0).abs() < 1e-9);
        let mid = survivor_factor(1970, 64);
        assert!(mid > 0.715 && mid < 1.0);
        assert!(
            (survivor_factor(1970, 55) - 0.715).abs() < 1e-9,
            "60 at the earliest"
        );
    }

    #[test]
    fn survivor_benefit_cases() {
        let pia = Money::from_dollars(30_000);
        // Died before claiming and before full retirement age: the full benefit.
        assert_eq!(survivor_benefit(pia, 1970, 67, 60, 1970, 67), pia);
        // Claimed at 70: the survivor keeps the delayed credits (124%).
        assert_eq!(
            survivor_benefit(pia, 1970, 70, 80, 1970, 67),
            pia.mul_rate(1.24)
        );
        // Claimed at 62 (70%): the widow's limit lifts it to 82.5%.
        assert_eq!(
            survivor_benefit(pia, 1970, 62, 80, 1970, 67),
            pia.mul_rate(0.825)
        );
        // Died at 69 without claiming: credits earned to 69.
        assert_eq!(
            survivor_benefit(pia, 1970, 70, 69, 1970, 67),
            pia.mul_rate(claim_factor(1970, 69 * 12))
        );
        // A young survivor starting at 60 gets 71.5%.
        assert_eq!(
            survivor_benefit(pia, 1970, 67, 60, 1972, 60),
            pia.mul_rate(0.715)
        );
    }

    mod in_the_plan {
        use super::*;
        use crate::projection::{fixtures::couple, project_constant, IncomeStream, SocialSecurity};

        fn with_b_benefit() -> crate::projection::PlanInput {
            let mut input = couple();
            input.social_security.push(SocialSecurity {
                person: 1,
                annual_benefit: Money::from_dollars(20_000),
                claim_age: 67,
            });
            input
        }

        fn row(p: &crate::projection::Projection, year: i32) -> &crate::projection::YearRow {
            p.rows.iter().find(|r| r.year == year).unwrap()
        }

        #[test]
        fn the_survivor_keeps_the_larger_benefit_and_spends_less() {
            let mut input = with_b_benefit();
            let both = project_constant(&input, 0.03);
            input.survivor = Some(sv()); // A dies in 2050 at 74
            let after = project_constant(&input, 0.03);
            assert_eq!(
                row(&both, 2051).social_security,
                Money::from_dollars(58_000)
            );
            assert_eq!(
                row(&after, 2050).social_security,
                Money::from_dollars(58_000),
                "both alive in the year of death"
            );
            assert_eq!(
                row(&after, 2051).social_security,
                Money::from_dollars(38_000)
            );
            let base = row(&both, 2052).spending;
            assert_eq!(row(&after, 2052).spending, base.mul_rate(0.7));
            // Final expenses in the year of death.
            assert_eq!(
                row(&after, 2050).spending,
                row(&both, 2050).spending + DEFAULT_FINAL_COSTS
            );
        }

        #[test]
        fn the_plan_runs_to_the_survivors_horizon() {
            let mut input = couple();
            let both = project_constant(&input, 0.03);
            assert_eq!(both.rows.last().unwrap().year, 1976 + 95);
            input.survivor = Some(sv());
            let after = project_constant(&input, 0.03);
            assert_eq!(after.rows.last().unwrap().year, 1978 + 95);
        }

        #[test]
        fn single_filing_costs_more_tax_on_the_same_income() {
            let mut input = with_b_benefit();
            input.spending_rule = crate::projection::SpendingRule::Fixed;
            let mut s = sv();
            s.spending_share = 1.0;
            s.final_costs = Money::ZERO;
            input.survivor = Some(s);
            let after = project_constant(&input, 0.03);
            // Same spending, less Social Security and single brackets: more is drawn, and the
            // tax rate on it is higher.
            let both = project_constant(&with_b_benefit(), 0.03);
            assert!(row(&after, 2055).withdrawals > row(&both, 2055).withdrawals);
            assert!(row(&after, 2055).marginal_rate >= row(&both, 2055).marginal_rate);
        }

        #[test]
        fn wages_stop_pensions_pay_the_survivor_share_and_insurance_comes_in() {
            let mut input = couple();
            input.streams.push(IncomeStream {
                label: "B pension".into(),
                person: 1,
                annual_gross: Money::from_dollars(20_000),
                start_year: 2026,
                end_year: 2100,
                traditional_contribution: Money::ZERO,
                self_employed: false,
                payroll_exempt: true,
                pension: true,
                public_pension: false,
                military_pension: false,
                employer_match: Money::ZERO,
                hsa: Money::ZERO,
            });
            let both = project_constant(&input, 0.03);
            input.survivor = Some(Survivor {
                deceased: 1,
                death_year: 2030,
                insurance: Money::from_dollars(500_000),
                ..sv()
            });
            let after = project_constant(&input, 0.03);
            // A still earns; B's pension is halved from 2031 (it isn't a wage, so `earned`
            // counts only A's salary either way).
            assert_eq!(row(&after, 2031).earned, row(&both, 2031).earned);
            // The insurance lands in 2030 and the plan ends where A's does.
            assert!(row(&after, 2030).end_balance > row(&both, 2030).end_balance);
            assert_eq!(after.rows.last().unwrap().year, 1976 + 95);
            // Halving the pension costs money later on, before insurance is counted.
            input.survivor = Some(Survivor {
                deceased: 1,
                death_year: 2030,
                spending_share: 1.0,
                final_costs: Money::ZERO,
                ..sv()
            });
            let no_cover = project_constant(&input, 0.03);
            assert!(no_cover.final_balance() < both.final_balance());
        }

        #[test]
        fn rmds_follow_the_survivor_after_rollover() {
            let mut input = couple();
            input.traditional_split = vec![0.5, 0.5];
            input.survivor = Some(sv());
            let p = project_constant(&input, 0.03);
            // B owns everything after 2050; their distributions start at 75, in 2053.
            assert_eq!(row(&p, 2052).rmd, Money::ZERO);
            assert!(row(&p, 2053).rmd > Money::ZERO);
        }
    }
}
