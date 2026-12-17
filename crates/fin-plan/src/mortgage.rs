//! Mortgage math: the four loan numbers that lock together (balance, rate, payment, months
//! left), the balance a loan should have reached from its original amount, start and term, the
//! month-by-month schedule with extra payments, PMI that stops at 78% of the home's original
//! value, an adjustable rate that resets, and the interest a year that could be deducted.
//!
//! Payments here are principal and interest only. Escrow (property tax and insurance) and PMI
//! are paid on top and never reduce the balance. All money is integer cents; rates are
//! hundredths of a percent (650 is 6.5%).
use serde::{Deserialize, Serialize};

/// Longest mortgage term handled: 50 years.
pub const MAX_MONTHS: i64 = 600;

/// Interest on `balance` for one month at `apr_bp`, rounded to the nearest cent.
pub fn month_interest(balance: i64, apr_bp: i64) -> i64 {
    let n = balance as i128 * apr_bp as i128;
    ((n + 60_000) / 120_000) as i64
}

/// The level monthly principal and interest that clears `balance` in `months`, rounded up.
pub fn payment(balance: i64, apr_bp: i64, months: i64) -> Option<i64> {
    if balance <= 0 || months <= 0 || apr_bp < 0 {
        return None;
    }
    let p = balance as f64;
    let n = months as f64;
    let r = apr_bp as f64 / 120_000.0;
    let pay = if r == 0.0 {
        p / n
    } else {
        p * r / (1.0 - (1.0 + r).powf(-n))
    };
    Some((pay - 1e-9).ceil() as i64)
}

/// Months a payment takes to clear `balance`, or None when it never covers the interest.
pub fn months_to_clear(balance: i64, apr_bp: i64, pay: i64) -> Option<i64> {
    if balance <= 0 || pay <= 0 || apr_bp < 0 {
        return None;
    }
    let r = apr_bp as f64 / 120_000.0;
    let b = balance as f64;
    let p = pay as f64;
    let n = if r == 0.0 {
        (b / p).ceil()
    } else {
        if p <= b * r {
            return None;
        }
        (-(1.0 - b * r / p).ln() / (1.0 + r).ln() - 1e-9).ceil()
    };
    let n = n as i64;
    (n <= MAX_MONTHS * 2).then_some(n.max(1))
}

/// The balance a payment of `pay` for `months` pays off at `apr_bp` (present value), in cents.
pub fn balance_for(apr_bp: i64, pay: i64, months: i64) -> Option<i64> {
    if pay <= 0 || months <= 0 || apr_bp < 0 {
        return None;
    }
    let r = apr_bp as f64 / 120_000.0;
    let n = months as f64;
    let p = pay as f64;
    let b = if r == 0.0 {
        p * n
    } else {
        p * (1.0 - (1.0 + r).powf(-n)) / r
    };
    Some(b.round() as i64)
}

/// The yearly rate at which `pay` for `months` clears `balance`, to a hundredth of a percent.
pub fn rate_for(balance: i64, pay: i64, months: i64) -> Option<i64> {
    if balance <= 0 || pay <= 0 || months <= 0 {
        return None;
    }
    // A payment that clears the balance with no interest at all, or less, means 0%.
    if pay * months <= balance {
        return (pay * months == balance).then_some(0);
    }
    let pv = |bp: f64| {
        let r = bp / 120_000.0;
        if r == 0.0 {
            pay as f64 * months as f64
        } else {
            pay as f64 * (1.0 - (1.0 + r).powf(-(months as f64))) / r
        }
    };
    let (mut lo, mut hi) = (0.0_f64, 10_000.0_f64);
    if pv(hi) > balance as f64 {
        return None;
    }
    for _ in 0..80 {
        let mid = (lo + hi) / 2.0;
        if pv(mid) > balance as f64 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(((lo + hi) / 2.0).round() as i64)
}

/// The four loan numbers, any of which may be unknown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoanNumbers {
    pub balance_cents: Option<i64>,
    pub apr_bp: Option<i64>,
    /// Monthly principal and interest.
    pub payment_cents: Option<i64>,
    pub months_left: Option<i64>,
}

/// Which number was worked out from the other three.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Solved {
    Balance,
    Rate,
    Payment,
    Months,
}

/// Fills in the one missing number from the other three. With all four given they are returned
/// as they are; with two or more missing, None.
pub fn solve(n: LoanNumbers) -> Option<(LoanNumbers, Option<Solved>)> {
    let LoanNumbers {
        balance_cents: b,
        apr_bp: r,
        payment_cents: p,
        months_left: m,
    } = n;
    let out = |b, r, p, m| LoanNumbers {
        balance_cents: Some(b),
        apr_bp: Some(r),
        payment_cents: Some(p),
        months_left: Some(m),
    };
    match (b, r, p, m) {
        (Some(b), Some(r), Some(p), Some(m)) => Some((out(b, r, p, m), None)),
        (Some(b), Some(r), None, Some(m)) => {
            Some((out(b, r, payment(b, r, m)?, m), Some(Solved::Payment)))
        }
        (Some(b), Some(r), Some(p), None) => Some((
            out(b, r, p, months_to_clear(b, r, p)?),
            Some(Solved::Months),
        )),
        (None, Some(r), Some(p), Some(m)) => {
            Some((out(balance_for(r, p, m)?, r, p, m), Some(Solved::Balance)))
        }
        (Some(b), None, Some(p), Some(m)) => {
            Some((out(b, rate_for(b, p, m)?, p, m), Some(Solved::Rate)))
        }
        _ => None,
    }
}

/// What is still owed after `paid` scheduled monthly payments on a loan of `original` over
/// `term` months, with no extra payments.
pub fn scheduled_balance(original: i64, apr_bp: i64, term: i64, paid: i64) -> Option<i64> {
    let pay = payment(original, apr_bp, term)?;
    let mut bal = original;
    for _ in 0..paid.clamp(0, term) {
        let i = month_interest(bal, apr_bp);
        bal = (bal + i - pay).max(0);
    }
    Some(bal)
}

/// An adjustable rate: fixed for a while, then reset every so often.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Arm {
    /// Months the starting rate holds, counted from the loan's first payment (60 for a 5/1).
    pub fixed_months: i64,
    /// Months between resets after that (12 for a 5/1, 6 for a 5/6).
    pub adjust_every_months: i64,
    /// The rate expected after each reset: the index the person expects plus the margin.
    pub expected_bp: i64,
    /// Most the rate can change at the first reset, then at each later one.
    pub first_cap_bp: i64,
    pub periodic_cap_bp: i64,
    /// Highest the rate can ever go.
    pub lifetime_cap_bp: i64,
}

impl Arm {
    /// The rate in loan month `k` (0 is the first payment) given the starting rate and the rate
    /// the person expects; with `worst` the rate rises by the caps as fast as it can.
    pub fn rate_at(&self, start_bp: i64, k: i64, worst: bool) -> i64 {
        if k < self.fixed_months || self.adjust_every_months <= 0 {
            return start_bp;
        }
        let resets = 1 + (k - self.fixed_months) / self.adjust_every_months;
        let mut rate = start_bp;
        for i in 0..resets {
            let cap = if i == 0 {
                self.first_cap_bp
            } else {
                self.periodic_cap_bp
            };
            let cap = if cap <= 0 { 10_000 } else { cap };
            let target = if worst { rate + cap } else { self.expected_bp };
            rate = target.clamp(rate - cap, rate + cap);
            if self.lifetime_cap_bp > 0 {
                rate = rate.min(self.lifetime_cap_bp);
            }
            rate = rate.max(0);
        }
        rate
    }
}

/// What a mortgage looks like now, for its schedule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mortgage {
    pub balance_cents: i64,
    pub apr_bp: i64,
    /// Monthly principal and interest now.
    pub payment_cents: i64,
    /// Months left on the term.
    pub months_left: i64,
    /// Extra principal paid every month.
    #[serde(default)]
    pub extra_cents: i64,
    /// Monthly PMI, and the balance at or below which it stops (78% of the original value), or
    /// the number of months it still runs when the lender gave a date.
    #[serde(default)]
    pub pmi_cents: i64,
    #[serde(default)]
    pub pmi_stop_balance_cents: Option<i64>,
    #[serde(default)]
    pub pmi_months_left: Option<i64>,
    /// Adjustable rate, and how many payments have been made (to place the next reset).
    #[serde(default)]
    pub arm: Option<Arm>,
    #[serde(default)]
    pub payments_made: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Month {
    /// 0 is the next payment.
    pub index: i64,
    pub rate_bp: i64,
    pub interest_cents: i64,
    pub principal_cents: i64,
    pub pmi_cents: i64,
    /// Owed after this payment.
    pub balance_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub months: Vec<Month>,
    /// Payments until the balance reaches zero.
    pub months_to_payoff: i64,
    pub interest_cents: i64,
    /// PMI still to be paid, and the payment (0-based) after which it stops, if it does.
    pub pmi_total_cents: i64,
    pub pmi_ends_after: Option<i64>,
    /// Highest monthly principal and interest along the way (an adjustable rate can raise it).
    pub max_payment_cents: i64,
}

/// The month-by-month schedule from now. With an adjustable rate the payment is worked out again
/// at each reset over the months left; `worst` takes every reset at its cap.
pub fn schedule(m: &Mortgage, worst: bool) -> Schedule {
    let mut bal = m.balance_cents.max(0);
    let mut rate = m.apr_bp;
    let mut pay = m.payment_cents.max(0);
    let mut months = Vec::new();
    let mut interest = 0;
    let mut pmi_total = 0;
    let mut pmi_end = None;
    let mut max_pay = pay;
    let mut k = 0;
    while bal > 0 && k < MAX_MONTHS * 2 {
        let loan_month = m.payments_made + k;
        if let Some(arm) = &m.arm {
            let r = arm.rate_at(m.apr_bp, loan_month, worst);
            if r != rate {
                rate = r;
                let left = (m.months_left - k).max(1);
                pay = payment(bal, rate, left).unwrap_or(pay);
                max_pay = max_pay.max(pay);
            }
        }
        let i = month_interest(bal, rate);
        let principal = (pay + m.extra_cents - i).min(bal);
        if principal <= 0 && m.extra_cents <= 0 && pay <= i {
            // The payment never covers the interest: stop rather than run away.
            break;
        }
        let pmi_on = m.pmi_cents > 0
            && pmi_end.is_none()
            && match (m.pmi_months_left, m.pmi_stop_balance_cents) {
                (Some(left), _) => k < left,
                (None, Some(stop)) => bal > stop,
                (None, None) => true,
            };
        let pmi = if pmi_on { m.pmi_cents } else { 0 };
        if m.pmi_cents > 0 && !pmi_on && pmi_end.is_none() {
            pmi_end = Some(k - 1);
        }
        bal -= principal.max(0);
        interest += i;
        pmi_total += pmi;
        months.push(Month {
            index: k,
            rate_bp: rate,
            interest_cents: i,
            principal_cents: principal.max(0),
            pmi_cents: pmi,
            balance_cents: bal,
        });
        k += 1;
    }
    if m.pmi_cents > 0 && pmi_end.is_none() && !months.is_empty() {
        pmi_end = Some(months.len() as i64 - 1);
    }
    Schedule {
        months_to_payoff: if bal <= 0 { k } else { 0 },
        months,
        interest_cents: interest,
        pmi_total_cents: pmi_total,
        pmi_ends_after: pmi_end,
        max_payment_cents: max_pay,
    }
}

/// The mortgage-interest limit on acquisition debt: $750,000 ($375,000 married filing
/// separately) for loans taken out after December 15, 2017, made permanent by the 2025 tax law;
/// $1,000,000 ($500,000) for older loans.
pub fn interest_limit_cents(taken_after_2017_12_15: bool, married_separate: bool) -> i64 {
    let full = if taken_after_2017_12_15 {
        75_000_000
    } else {
        100_000_000
    };
    if married_separate {
        full / 2
    } else {
        full
    }
}

/// Mortgage interest that can be deducted: all of it when the average balance is within the
/// limit, else the share the limit covers (IRS Publication 936's simplified method).
pub fn deductible_interest(
    interest_cents: i64,
    average_balance_cents: i64,
    limit_cents: i64,
) -> i64 {
    if average_balance_cents <= limit_cents || average_balance_cents <= 0 {
        return interest_cents;
    }
    (interest_cents as i128 * limit_cents as i128 / average_balance_cents as i128) as i64
}

/// PMI that can be deducted (as mortgage interest, from 2026): it phases out by 10% for each
/// $1,000 of AGI over $100,000 ($500 over $50,000 married filing separately).
pub fn deductible_pmi(pmi_cents: i64, agi_cents: i64, married_separate: bool) -> i64 {
    let (start, step) = if married_separate {
        (5_000_000, 50_000)
    } else {
        (10_000_000, 100_000)
    };
    if agi_cents <= start {
        return pmi_cents;
    }
    let steps = (agi_cents - start + step - 1) / step;
    if steps >= 10 {
        0
    } else {
        pmi_cents * (10 - steps) / 10
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payment_on_a_300k_30_year_loan_at_6_5() {
        // Standard amortization: $1,896.20 a month.
        assert_eq!(payment(30_000_000, 650, 360), Some(189_621));
    }

    #[test]
    fn any_three_give_the_fourth() {
        let full = LoanNumbers {
            balance_cents: Some(30_000_000),
            apr_bp: Some(650),
            payment_cents: Some(189_621),
            months_left: Some(360),
        };
        let mut n = full;
        n.payment_cents = None;
        let (s, which) = solve(n).unwrap();
        assert_eq!(which, Some(Solved::Payment));
        assert_eq!(s.payment_cents, Some(189_621));

        let mut n = full;
        n.months_left = None;
        let (s, which) = solve(n).unwrap();
        assert_eq!(which, Some(Solved::Months));
        assert_eq!(s.months_left, Some(360));

        let mut n = full;
        n.balance_cents = None;
        let (s, _) = solve(n).unwrap();
        assert!((s.balance_cents.unwrap() - 30_000_000).abs() < 200);

        let mut n = full;
        n.apr_bp = None;
        let (s, which) = solve(n).unwrap();
        assert_eq!(which, Some(Solved::Rate));
        assert_eq!(s.apr_bp, Some(650));
    }

    #[test]
    fn two_missing_cannot_be_solved() {
        let n = LoanNumbers {
            balance_cents: Some(1_000_000),
            ..Default::default()
        };
        assert_eq!(solve(n), None);
    }

    #[test]
    fn a_payment_below_the_interest_never_clears() {
        assert_eq!(months_to_clear(30_000_000, 650, 100_000), None);
    }

    #[test]
    fn zero_rate_divides_evenly() {
        assert_eq!(payment(1_200_000, 0, 12), Some(100_000));
        assert_eq!(months_to_clear(1_200_000, 0, 100_000), Some(12));
        assert_eq!(rate_for(1_200_000, 100_000, 12), Some(0));
    }

    #[test]
    fn scheduled_balance_after_five_years() {
        // $300k at 6.5% over 30 years owes about $280,833 after 60 payments.
        let b = scheduled_balance(30_000_000, 650, 360, 60).unwrap();
        assert!((b - 28_083_300).abs() < 1_000, "{b}");
        assert_eq!(scheduled_balance(30_000_000, 650, 360, 360), Some(0));
    }

    fn loan() -> Mortgage {
        Mortgage {
            balance_cents: 30_000_000,
            apr_bp: 650,
            payment_cents: 189_621,
            months_left: 360,
            extra_cents: 0,
            pmi_cents: 0,
            pmi_stop_balance_cents: None,
            pmi_months_left: None,
            arm: None,
            payments_made: 0,
        }
    }

    #[test]
    fn schedule_pays_off_on_time() {
        let s = schedule(&loan(), false);
        assert_eq!(s.months_to_payoff, 360);
        assert_eq!(s.months.last().unwrap().balance_cents, 0);
        // About $382,600 of interest over the life of the loan.
        assert!(
            (s.interest_cents - 38_263_000).abs() < 20_000,
            "{}",
            s.interest_cents
        );
    }

    #[test]
    fn extra_principal_shortens_the_loan() {
        let mut m = loan();
        m.extra_cents = 20_000;
        let s = schedule(&m, false);
        assert!(s.months_to_payoff < 300, "{}", s.months_to_payoff);
        assert!(s.interest_cents < schedule(&loan(), false).interest_cents);
    }

    #[test]
    fn pmi_stops_at_78_percent_of_original_value() {
        let mut m = loan();
        m.pmi_cents = 15_000;
        // Bought for $333,333 with 10% down: PMI stops once the balance reaches $260,000.
        m.pmi_stop_balance_cents = Some(26_000_000);
        let s = schedule(&m, false);
        let end = s.pmi_ends_after.unwrap();
        assert!(s.months[end as usize].pmi_cents > 0);
        assert_eq!(s.months[end as usize + 1].pmi_cents, 0);
        assert!(s.months[end as usize].balance_cents <= 26_000_000 + 200_000);
        assert_eq!(s.pmi_total_cents, 15_000 * (end + 1));
    }

    #[test]
    fn pmi_with_a_date_runs_that_many_months() {
        let mut m = loan();
        m.pmi_cents = 10_000;
        m.pmi_months_left = Some(24);
        let s = schedule(&m, false);
        assert_eq!(s.pmi_total_cents, 240_000);
        assert_eq!(s.pmi_ends_after, Some(23));
    }

    #[test]
    fn arm_resets_and_respects_caps() {
        let arm = Arm {
            fixed_months: 60,
            adjust_every_months: 12,
            expected_bp: 900,
            first_cap_bp: 200,
            periodic_cap_bp: 100,
            lifetime_cap_bp: 1_050,
        };
        assert_eq!(arm.rate_at(550, 59, false), 550);
        assert_eq!(arm.rate_at(550, 60, false), 750);
        assert_eq!(arm.rate_at(550, 72, false), 850);
        assert_eq!(arm.rate_at(550, 84, false), 900);
        assert_eq!(arm.rate_at(550, 200, true), 1_050);
        let mut m = loan();
        m.apr_bp = 550;
        m.payment_cents = payment(30_000_000, 550, 360).unwrap();
        m.arm = Some(arm);
        let s = schedule(&m, false);
        assert_eq!(s.months_to_payoff, 360);
        assert!(s.max_payment_cents > m.payment_cents);
        assert!(schedule(&m, true).interest_cents > s.interest_cents);
    }

    #[test]
    fn interest_limit_prorates_big_loans() {
        let lim = interest_limit_cents(true, false);
        assert_eq!(lim, 75_000_000);
        assert_eq!(deductible_interest(4_000_000, 50_000_000, lim), 4_000_000);
        assert_eq!(deductible_interest(6_000_000, 100_000_000, lim), 4_500_000);
        assert_eq!(interest_limit_cents(false, true), 50_000_000);
    }

    #[test]
    fn pmi_deduction_phases_out() {
        assert_eq!(deductible_pmi(120_000, 9_000_000, false), 120_000);
        assert_eq!(deductible_pmi(120_000, 10_050_000, false), 108_000);
        assert_eq!(deductible_pmi(120_000, 11_000_000, false), 0);
        assert_eq!(deductible_pmi(120_000, 5_100_000, true), 96_000);
        assert_eq!(deductible_pmi(120_000, 5_600_000, true), 0);
    }
}
