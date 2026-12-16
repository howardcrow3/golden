//! Student loans: what each federal repayment plan asks you to pay, month by month, and whether
//! anything is forgiven at the end.
//!
//! Rules as of December 2026 (after the One Big Beautiful Bill Act, Pub. L. 119-21):
//! - Standard (10 years), Graduated (10 years, payments rise every two years) and Extended (25
//!   years) stay open to borrowers with loans made before July 1, 2026.
//! - New loans from July 1, 2026 get the Tiered Standard plan (10, 15, 20 or 25 years by
//!   balance: under $25,000, under $50,000, under $100,000, or more) or the Repayment Assistance
//!   Plan (RAP).
//! - RAP: 1% to 10% of AGI by $10,000 bracket (10% over $100,000), $10 a month at least, less $50
//!   a month per dependent; interest the payment doesn't cover is waived, and when a payment
//!   cuts principal by less than $50 the government makes up the difference (up to the payment
//!   itself). What is left after 360 qualifying payments is forgiven.
//! - IBR stays: 10% of income above 150% of the poverty line for loans from July 1, 2014 (20
//!   years to forgiveness), 15% for older borrowers (25 years). It never asks more than the
//!   10-year standard payment.
//! - PAYE (10%, 20 years) and ICR (20% of income above the poverty line, 25 years) close on July
//!   1, 2028; borrowers still in them move to RAP, keeping the months they have made. SAVE has
//!   ended (Missouri v. Trump settlement, March 2026) and is not offered.
//! - PSLF: forgiven after 120 qualifying payments while working for government or a nonprofit,
//!   on IBR, ICR, PAYE, RAP or the 10-year standard plan (not Tiered Standard). Tax-free.
//! - Tax: forgiveness at the end of an income-driven plan is taxable federal income from 2026
//!   (the American Rescue Plan exclusion covered 2021 through 2025 only). PSLF, death and
//!   disability discharges are not taxed.
//!
//! Sources: Federal Student Aid and NCLC summaries of the July 2026 changes; IRS Taxpayer
//! Advocate, "What to know about student loan forgiveness and your taxes" (March 2026); HHS 2026
//! poverty guidelines (91 FR, January 15, 2026); Direct Loan rates for 2026-27 (Federal Register
//! 2026-18493).
#![allow(clippy::inconsistent_digit_grouping)] // money in cents reads as dollars_cents
use fin_core::Money;
use serde::{Deserialize, Serialize};

/// HHS poverty guideline for 2026, 48 states and DC: one person, and each person more.
pub const POVERTY_2026_FIRST: i64 = 15_960_00;
pub const POVERTY_2026_EACH_MORE: i64 = 5_680_00;
/// Fixed rates for Direct Loans first disbursed July 1, 2026 to June 30, 2027.
pub const RATE_2026_UNDERGRAD_BP: i32 = 652;
pub const RATE_2026_GRAD_BP: i32 = 807;
pub const RATE_2026_PLUS_BP: i32 = 907;
/// The year PAYE and ICR close (July 1, 2028); their borrowers move to RAP.
pub const PAYE_ICR_END: (i32, u32) = (2028, 7);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepaymentPlan {
    /// Fixed payments over 10 years (or the months left, when given).
    #[default]
    Standard,
    /// New loans from July 2026: fixed payments over 10 to 25 years by balance.
    TieredStandard,
    /// 10 years, starting low and rising every two years.
    Graduated,
    /// Fixed payments over 25 years.
    Extended,
    /// Income-based repayment, loans from July 2014: 10% of income over 150% of poverty, 20 years.
    Ibr,
    /// Income-based repayment for older borrowers: 15%, 25 years.
    IbrOld,
    /// Pay As You Earn: 10%, 20 years; moves to RAP in July 2028.
    Paye,
    /// Income-contingent: 20% of income over the poverty line, 25 years; moves to RAP in July 2028.
    Icr,
    /// Repayment Assistance Plan: 1-10% of AGI, 30 years.
    Rap,
    /// A private loan (or any loan with a set payment): the payment you give, or amortized over
    /// the months left.
    Private,
}

impl RepaymentPlan {
    pub fn income_driven(self) -> bool {
        matches!(
            self,
            RepaymentPlan::Ibr
                | RepaymentPlan::IbrOld
                | RepaymentPlan::Paye
                | RepaymentPlan::Icr
                | RepaymentPlan::Rap
        )
    }

    /// Months of qualifying payments before what is left is forgiven (None: never).
    pub fn forgiveness_months(self) -> Option<u32> {
        match self {
            RepaymentPlan::Ibr | RepaymentPlan::Paye => Some(240),
            RepaymentPlan::IbrOld | RepaymentPlan::Icr => Some(300),
            RepaymentPlan::Rap => Some(360),
            _ => None,
        }
    }

    /// Whether payments under this plan count toward PSLF.
    pub fn counts_for_pslf(self) -> bool {
        self.income_driven() || self == RepaymentPlan::Standard
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StudentLoan {
    pub balance: Money,
    /// Yearly interest rate, 0.0652 for 6.52%.
    pub rate: f64,
    pub plan: RepaymentPlan,
    /// The monthly payment you make now, when known (used by Standard and Private as is).
    pub payment: Option<Money>,
    /// Months left on a fixed plan, when known.
    pub months_left: Option<u32>,
    /// First year of repayment (after school or a deferment); interest builds until then.
    pub repay_from: Option<i32>,
    /// Working for government or a nonprofit and aiming for PSLF.
    pub pslf: bool,
    /// The last year of qualifying PSLF work (None: until it is forgiven).
    pub pslf_until: Option<i32>,
    /// Qualifying PSLF payments made so far.
    pub pslf_done: u32,
    /// Payments made so far toward income-driven forgiveness.
    pub idr_done: u32,
    /// Dollars a month more than required, paid on top.
    pub extra: Money,
}

/// What the household looks like in a year, for income-driven payments.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct YearIncome {
    /// Adjusted gross income counted for the loan (the household's on a joint return).
    pub agi: Money,
    /// People in the family (borrower, spouse when counted, dependents).
    pub family_size: u32,
    /// Dependents on the return (RAP takes $50 a month off for each).
    pub dependents: u32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoanYear {
    pub year: i32,
    /// What you pay this year (with any extra).
    pub paid_cents: i64,
    pub interest_cents: i64,
    /// Interest the government waived (RAP) plus its principal match.
    pub help_cents: i64,
    pub end_balance_cents: i64,
    /// Forgiven this year, and how much of that is taxable income.
    pub forgiven_cents: i64,
    pub taxable_forgiven_cents: i64,
    /// The plan in force at the end of the year (PAYE and ICR become RAP).
    pub plan: RepaymentPlan,
    /// The required monthly payment in the year's last paying month.
    pub monthly_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoanSchedule {
    pub years: Vec<LoanYear>,
    pub paid_off_year: Option<i32>,
    pub forgiven_year: Option<i32>,
    /// "pslf" or "idr" when something is forgiven.
    pub forgiven_by: Option<String>,
    pub forgiven_cents: i64,
    pub taxable_forgiven_cents: i64,
    pub total_paid_cents: i64,
    pub total_interest_cents: i64,
    /// The first required monthly payment.
    pub first_monthly_cents: i64,
}

/// The poverty guideline for a family of `size` (2026, 48 states), in cents.
pub fn poverty_line(size: u32) -> i64 {
    POVERTY_2026_FIRST + POVERTY_2026_EACH_MORE * (size.max(1) as i64 - 1)
}

/// Monthly payment that pays `balance` off in `months` at yearly `rate`.
pub fn amortized(balance: f64, rate: f64, months: u32) -> f64 {
    if months == 0 {
        return balance;
    }
    let r = rate / 12.0;
    if r.abs() < 1e-12 {
        return balance / months as f64;
    }
    balance * r / (1.0 - (1.0 + r).powi(-(months as i32)))
}

/// Tiered Standard months by balance (new loans from July 2026).
pub fn tiered_months(balance: Money) -> u32 {
    let d = balance.cents();
    if d < 25_000_00 {
        120
    } else if d < 50_000_00 {
        180
    } else if d < 100_000_00 {
        240
    } else {
        300
    }
}

/// RAP's yearly payment before the dependent allowance: a share of AGI by bracket.
pub fn rap_yearly(agi: Money) -> i64 {
    let a = agi.cents();
    if a <= 10_000_00 {
        return 120_00;
    }
    let bracket = ((a - 1) / 10_000_00).min(10); // 10,001-20,000 -> 1
    a * bracket / 100
}

/// RAP's monthly payment for a year: the bracket share of AGI over 12, less $50 per
/// dependent, at least $10.
pub fn rap_monthly(inc: &YearIncome) -> i64 {
    let m = rap_yearly(inc.agi) / 12 - 50_00 * inc.dependents as i64;
    m.max(10_00)
}

/// The income-driven monthly payment under IBR, PAYE or ICR.
fn idr_monthly(plan: RepaymentPlan, inc: &YearIncome) -> f64 {
    let (share, times_poverty) = match plan {
        RepaymentPlan::Ibr | RepaymentPlan::Paye => (0.10, 1.5),
        RepaymentPlan::IbrOld => (0.15, 1.5),
        RepaymentPlan::Icr => (0.20, 1.0),
        _ => (0.0, 0.0),
    };
    let floor = poverty_line(inc.family_size) as f64 * times_poverty;
    ((inc.agi.cents() as f64 - floor).max(0.0) * share / 12.0).max(0.0)
}

/// Graduated: the first payment, rising 15% every two years, that clears the loan in 10 years.
fn graduated_first(balance: f64, rate: f64) -> f64 {
    let clears = |p0: f64| {
        let mut b = balance;
        for m in 0..120u32 {
            let pay = p0 * 1.15f64.powi((m / 24) as i32);
            b = b * (1.0 + rate / 12.0) - pay;
        }
        b <= 0.0
    };
    let (mut lo, mut hi) = (0.0, amortized(balance, rate, 120) * 1.5 + 1.0);
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        if clears(mid) {
            hi = mid
        } else {
            lo = mid
        }
    }
    // Never less than the interest, so the balance does not grow.
    hi.max(balance * rate / 12.0)
}

/// Run the loan month by month from January of `first_year` through `last_year`.
pub fn simulate(
    loan: &StudentLoan,
    first_year: i32,
    last_year: i32,
    income: &dyn Fn(i32) -> YearIncome,
) -> LoanSchedule {
    let mut out = LoanSchedule::default();
    let mut principal = loan.balance.cents().max(0) as f64;
    // Unpaid interest on income-driven plans is kept apart, not added to principal.
    let mut unpaid = 0.0f64;
    let rate = loan.rate.max(0.0);
    let mut plan = loan.plan;
    let mut pslf_done = loan.pslf_done;
    let mut idr_done = loan.idr_done;
    let start = loan.repay_from.unwrap_or(first_year).max(first_year);
    // Fixed payment plans settle their payment when repayment starts.
    let mut fixed: Option<f64> = None;
    let mut month_index_fixed = 0u32;
    let mut grad_first = 0.0f64;
    // The 10-year standard payment at entry: IBR and PAYE never ask for more.
    let mut cap10 = 0.0f64;
    let mut done = principal <= 0.0;
    let mut first_monthly: Option<f64> = None;

    for year in first_year..=last_year {
        let mut row = LoanYear {
            year,
            plan,
            ..Default::default()
        };
        if done {
            out.years.push(row);
            continue;
        }
        let inc = income(year);
        for month in 1..=12u32 {
            if done {
                break;
            }
            let interest = principal * rate / 12.0;
            row.interest_cents += interest.round() as i64;
            out.total_interest_cents += interest.round() as i64;
            if year < start {
                // In school or deferred: interest builds and is added when repayment starts.
                unpaid += interest;
                continue;
            }
            if fixed.is_none() && cap10 == 0.0 {
                // Repayment begins: capitalize what built up, then set the payment.
                principal += unpaid;
                unpaid = 0.0;
                cap10 = amortized(principal, rate, 120);
                grad_first = graduated_first(principal, rate);
                fixed = match plan {
                    RepaymentPlan::Standard | RepaymentPlan::Private => Some(
                        loan.payment
                            .map(|p| p.cents() as f64)
                            .filter(|p| *p > 0.0)
                            .unwrap_or_else(|| {
                                amortized(principal, rate, loan.months_left.unwrap_or(120))
                            }),
                    ),
                    RepaymentPlan::TieredStandard => Some(amortized(
                        principal,
                        rate,
                        loan.months_left
                            .unwrap_or_else(|| tiered_months(Money::from_cents(principal as i64))),
                    )),
                    RepaymentPlan::Extended => {
                        Some(amortized(principal, rate, loan.months_left.unwrap_or(300)))
                    }
                    _ => None,
                };
            }
            if matches!(plan, RepaymentPlan::Paye | RepaymentPlan::Icr)
                && (year, month) >= PAYE_ICR_END
            {
                plan = RepaymentPlan::Rap;
            }
            let required = match plan {
                RepaymentPlan::Graduated => {
                    grad_first * 1.15f64.powi((month_index_fixed / 24) as i32)
                }
                RepaymentPlan::Rap => rap_monthly(&inc) as f64,
                RepaymentPlan::Ibr | RepaymentPlan::IbrOld | RepaymentPlan::Paye => {
                    idr_monthly(plan, &inc).min(cap10)
                }
                RepaymentPlan::Icr => idr_monthly(plan, &inc),
                _ => fixed.unwrap_or(0.0),
            };
            month_index_fixed += 1;
            first_monthly.get_or_insert(required);
            row.monthly_cents = required.round() as i64;
            let owed = principal + unpaid + interest;
            let pay = (required + loan.extra.cents() as f64).min(owed).max(0.0);
            // The payment goes to this month's interest, then interest left from before,
            // then principal.
            let mut left = pay;
            let to_interest = left.min(interest);
            left -= to_interest;
            let short = interest - to_interest;
            let mut help = 0.0;
            if plan == RepaymentPlan::Rap {
                // RAP waives the interest the payment does not cover.
                help += short;
            } else {
                unpaid += short;
            }
            let to_unpaid = left.min(unpaid);
            unpaid -= to_unpaid;
            left -= to_unpaid;
            let to_principal = left.min(principal);
            principal -= to_principal;
            if plan == RepaymentPlan::Rap && to_principal < 50_00.0 && principal > 0.0 {
                // The principal match: up to $50 of principal reduction, never more than the
                // payment itself.
                let m = (50_00.0 - to_principal).min(pay).min(principal);
                principal -= m;
                help += m;
            }
            row.paid_cents += pay.round() as i64;
            row.help_cents += help.round() as i64;
            out.total_paid_cents += pay.round() as i64;
            if principal + unpaid < 0.5 {
                principal = 0.0;
                unpaid = 0.0;
                done = true;
                out.paid_off_year = Some(year);
                break;
            }
            // Count qualifying months.
            if plan.income_driven() {
                idr_done += 1;
            }
            let pslf_working = loan.pslf && loan.pslf_until.is_none_or(|y| year <= y);
            if pslf_working && plan.counts_for_pslf() {
                pslf_done += 1;
            }
            let pslf_due = loan.pslf && pslf_done >= 120;
            let idr_due = plan.forgiveness_months().is_some_and(|n| idr_done >= n);
            if pslf_due || idr_due {
                let left = (principal + unpaid).round() as i64;
                row.forgiven_cents += left;
                out.forgiven_cents += left;
                out.forgiven_year = Some(year);
                if pslf_due {
                    out.forgiven_by = Some("pslf".into());
                } else {
                    // Taxable federal income from 2026 on.
                    row.taxable_forgiven_cents += left;
                    out.taxable_forgiven_cents += left;
                    out.forgiven_by = Some("idr".into());
                }
                principal = 0.0;
                unpaid = 0.0;
                done = true;
                break;
            }
        }
        row.plan = plan;
        row.end_balance_cents = (principal + unpaid).round() as i64;
        out.years.push(row);
    }
    out.first_monthly_cents = first_monthly.unwrap_or(0.0).round() as i64;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loan(balance: i64, plan: RepaymentPlan) -> StudentLoan {
        StudentLoan {
            balance: Money::from_dollars(balance),
            rate: 0.0652,
            plan,
            payment: None,
            months_left: None,
            repay_from: None,
            pslf: false,
            pslf_until: None,
            pslf_done: 0,
            idr_done: 0,
            extra: Money::ZERO,
        }
    }

    fn income(agi: i64, size: u32, deps: u32) -> impl Fn(i32) -> YearIncome {
        move |_| YearIncome {
            agi: Money::from_dollars(agi),
            family_size: size,
            dependents: deps,
        }
    }

    #[test]
    fn standard_pays_off_in_ten_years() {
        let s = simulate(
            &loan(30_000, RepaymentPlan::Standard),
            2027,
            2045,
            &income(60_000, 1, 0),
        );
        assert_eq!(s.paid_off_year, Some(2036));
        // $30,000 at 6.52% over 120 months is about $341 a month.
        assert!(
            (s.first_monthly_cents - 341_00).abs() < 100,
            "{}",
            s.first_monthly_cents
        );
        assert!(s.forgiven_year.is_none());
        assert!(s.total_paid_cents > 30_000_00);
        assert_eq!(s.years.last().unwrap().end_balance_cents, 0);
    }

    #[test]
    fn tiered_standard_uses_the_balance_tiers() {
        assert_eq!(tiered_months(Money::from_dollars(24_999)), 120);
        assert_eq!(tiered_months(Money::from_dollars(25_000)), 180);
        assert_eq!(tiered_months(Money::from_dollars(60_000)), 240);
        assert_eq!(tiered_months(Money::from_dollars(100_000)), 300);
        let s = simulate(
            &loan(60_000, RepaymentPlan::TieredStandard),
            2027,
            2060,
            &income(80_000, 1, 0),
        );
        assert_eq!(s.paid_off_year, Some(2046));
    }

    #[test]
    fn graduated_starts_low_rises_and_clears_in_ten_years() {
        let s = simulate(
            &loan(30_000, RepaymentPlan::Graduated),
            2027,
            2045,
            &income(60_000, 1, 0),
        );
        let std = amortized(30_000_00.0, 0.0652, 120);
        assert!((s.first_monthly_cents as f64) < std);
        assert!(s.years[9].monthly_cents > s.years[0].monthly_cents);
        assert!(
            matches!(s.paid_off_year, Some(2035 | 2036)),
            "{:?}",
            s.paid_off_year
        );
    }

    #[test]
    fn rap_payments_follow_the_brackets() {
        assert_eq!(rap_yearly(Money::from_dollars(9_000)), 120_00);
        assert_eq!(rap_yearly(Money::from_dollars(15_000)), 150_00);
        assert_eq!(rap_yearly(Money::from_dollars(55_000)), 2_750_00);
        assert_eq!(rap_yearly(Money::from_dollars(250_000)), 25_000_00);
        // $55,000 AGI and two dependents: 2,750 / 12 - 100 = $129.16 a month.
        let m = rap_monthly(&YearIncome {
            agi: Money::from_dollars(55_000),
            family_size: 3,
            dependents: 2,
        });
        assert_eq!(m, 12_916);
        // Never below $10.
        let low = rap_monthly(&YearIncome {
            agi: Money::from_dollars(25_000),
            family_size: 4,
            dependents: 3,
        });
        assert_eq!(low, 10_00);
    }

    #[test]
    fn rap_waives_interest_and_matches_principal_so_the_balance_falls() {
        let s = simulate(
            &loan(60_000, RepaymentPlan::Rap),
            2027,
            2030,
            &income(30_000, 1, 0),
        );
        // $60k at 6.52% is $326 a month of interest; the $75 payment covers little of it.
        let y = &s.years[0];
        assert!(y.help_cents > 0);
        assert!(y.end_balance_cents < 60_000_00, "{}", y.end_balance_cents);
        assert!(s.years[3].end_balance_cents < y.end_balance_cents);
    }

    #[test]
    fn rap_forgives_after_thirty_years_and_it_is_taxable() {
        let s = simulate(
            &loan(80_000, RepaymentPlan::Rap),
            2027,
            2070,
            &income(40_000, 1, 0),
        );
        assert_eq!(s.forgiven_year, Some(2056));
        assert_eq!(s.forgiven_by.as_deref(), Some("idr"));
        assert!(s.taxable_forgiven_cents > 0);
        assert_eq!(s.taxable_forgiven_cents, s.forgiven_cents);
    }

    #[test]
    fn ibr_is_capped_at_the_standard_payment_and_forgives_at_twenty_years() {
        let high = simulate(
            &loan(30_000, RepaymentPlan::Ibr),
            2027,
            2060,
            &income(400_000, 1, 0),
        );
        let std = amortized(30_000_00.0, 0.0652, 120).round() as i64;
        assert_eq!(high.first_monthly_cents, std);
        assert!(high.forgiven_year.is_none());
        let mut l = loan(150_000, RepaymentPlan::Ibr);
        l.idr_done = 120;
        let low = simulate(&l, 2027, 2060, &income(50_000, 2, 1));
        // 120 more payments: ten years.
        assert_eq!(low.forgiven_year, Some(2036));
        assert!(low.taxable_forgiven_cents > 100_000_00);
        // 10% of (50,000 - 1.5 x 21,640) / 12.
        let expect = ((50_000_00.0f64 - 1.5 * 21_640_00.0) * 0.10 / 12.0).round() as i64;
        assert_eq!(low.first_monthly_cents, expect);
    }

    #[test]
    fn paye_moves_to_rap_in_july_2028_keeping_its_months() {
        let mut l = loan(90_000, RepaymentPlan::Paye);
        l.idr_done = 200;
        let s = simulate(&l, 2027, 2060, &income(45_000, 1, 0));
        assert_eq!(s.years[0].plan, RepaymentPlan::Paye);
        assert_eq!(s.years[1].plan, RepaymentPlan::Rap);
        // 200 + 160 = 360 months: 13 years and 4 months from January 2027.
        assert_eq!(s.forgiven_year, Some(2040));
    }

    #[test]
    fn pslf_forgives_tax_free_after_120_payments() {
        let mut l = loan(120_000, RepaymentPlan::Ibr);
        l.pslf = true;
        l.pslf_done = 60;
        let s = simulate(&l, 2027, 2060, &income(70_000, 1, 0));
        assert_eq!(s.forgiven_year, Some(2031));
        assert_eq!(s.forgiven_by.as_deref(), Some("pslf"));
        assert!(s.forgiven_cents > 0);
        assert_eq!(s.taxable_forgiven_cents, 0);
        // Leaving public service stops the count.
        l.pslf_until = Some(2028);
        let s = simulate(&l, 2027, 2060, &income(70_000, 1, 0));
        assert_ne!(s.forgiven_by.as_deref(), Some("pslf"));
    }

    #[test]
    fn tiered_standard_does_not_count_for_pslf() {
        let mut l = loan(20_000, RepaymentPlan::TieredStandard);
        l.pslf = true;
        l.pslf_done = 119;
        let s = simulate(&l, 2027, 2040, &income(70_000, 1, 0));
        assert!(s.forgiven_year.is_none());
        assert!(s.paid_off_year.is_some());
    }

    #[test]
    fn deferment_builds_interest_then_capitalizes() {
        let mut l = loan(30_000, RepaymentPlan::Standard);
        l.repay_from = Some(2029);
        let s = simulate(&l, 2027, 2045, &income(60_000, 1, 0));
        assert_eq!(s.years[0].paid_cents, 0);
        assert_eq!(s.years[1].paid_cents, 0);
        assert!(s.first_monthly_cents > amortized(30_000_00.0, 0.0652, 120).round() as i64);
        assert_eq!(s.paid_off_year, Some(2038));
    }

    #[test]
    fn extra_payments_and_private_loans() {
        let mut l = loan(30_000, RepaymentPlan::Standard);
        l.extra = Money::from_dollars(200);
        let s = simulate(&l, 2027, 2045, &income(60_000, 1, 0));
        assert!(s.paid_off_year.unwrap() < 2036);
        let mut p = loan(10_000, RepaymentPlan::Private);
        p.payment = Some(Money::from_dollars(500));
        p.rate = 0.09;
        let s = simulate(&p, 2027, 2045, &income(60_000, 1, 0));
        assert_eq!(s.first_monthly_cents, 500_00);
        assert_eq!(s.paid_off_year, Some(2028));
        assert!(s.forgiven_year.is_none());
    }

    #[test]
    fn a_zero_balance_does_nothing() {
        let s = simulate(
            &loan(0, RepaymentPlan::Rap),
            2027,
            2030,
            &income(60_000, 1, 0),
        );
        assert_eq!(s.total_paid_cents, 0);
        assert_eq!(s.years.len(), 4);
    }

    #[test]
    fn poverty_lines_match_hhs_2026() {
        assert_eq!(poverty_line(1), 15_960_00);
        assert_eq!(poverty_line(4), 33_000_00);
    }
}
