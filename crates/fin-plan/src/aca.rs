//! Marketplace (ACA) cover before Medicare: the benchmark premium for the people covered and the
//! premium tax credit that lowers it, for 2026.
//!
//! Sources: applicable percentages from Rev. Proc. 2025-25 §3.01; poverty line from the HHS 2025
//! guidelines (see `harvest`); the US average benchmark (second-lowest silver) premium for a
//! 40-year-old, $625 a month in 2026, from KFF. Ages are scaled with the federal default age
//! curve. A real quote depends on the county, so this is a planning estimate.
use crate::harvest::{FPL_EXTRA_PERSON, FPL_ONE_PERSON};
use serde::Serialize;

/// US average 2026 benchmark premium for a 40-year-old, per month, in cents (KFF).
pub const BENCHMARK_40_MONTHLY_CENTS: i64 = 62_500;

/// (income as % of the poverty line from, to, initial %, final %), Rev. Proc. 2025-25.
#[allow(clippy::approx_constant)] // 3.14% is the IRS figure, not pi.
const BANDS: [(f64, f64, f64, f64); 6] = [
    (0.0, 133.0, 2.10, 2.10),
    (133.0, 150.0, 3.14, 4.19),
    (150.0, 200.0, 4.19, 6.60),
    (200.0, 250.0, 6.60, 8.44),
    (250.0, 300.0, 8.44, 9.96),
    (300.0, 400.0, 9.96, 9.96),
];

/// Federal default age curve (adults), relative to age 21.
const AGE_CURVE: [(i32, f64); 10] = [
    (21, 1.000),
    (25, 1.004),
    (30, 1.135),
    (35, 1.222),
    (40, 1.278),
    (45, 1.500),
    (50, 1.786),
    (55, 2.230),
    (60, 2.714),
    (64, 3.000),
];
/// Children under 15 on the same curve.
const CHILD_FACTOR: f64 = 0.765;

/// Share of income expected toward the benchmark plan, as a fraction (0.0996 is 9.96%), or
/// None above 400% of the poverty line, where no credit is paid in 2026.
pub fn applicable_share(fpl_percent: f64) -> Option<f64> {
    if fpl_percent > 400.0 {
        return None;
    }
    let (lo, hi, a, b) = BANDS
        .iter()
        .copied()
        .find(|(lo, hi, _, _)| fpl_percent >= *lo && fpl_percent < *hi)
        .unwrap_or(BANDS[5]);
    let t = if hi > lo {
        ((fpl_percent - lo) / (hi - lo)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Some((a + (b - a) * t) / 100.0)
}

/// Age factor on the federal default curve (1.0 at 21, 3.0 from 64).
pub fn age_factor(age: i32) -> f64 {
    if age < 15 {
        return CHILD_FACTOR;
    }
    if age <= 21 {
        return 1.0;
    }
    if age >= 64 {
        return 3.0;
    }
    for w in AGE_CURVE.windows(2) {
        let ((a0, f0), (a1, f1)) = (w[0], w[1]);
        if age >= a0 && age <= a1 {
            return f0 + (f1 - f0) * (age - a0) as f64 / (a1 - a0) as f64;
        }
    }
    1.0
}

pub fn poverty_line_cents(household_size: i64) -> i64 {
    let size = household_size.max(1);
    (FPL_ONE_PERSON + FPL_EXTRA_PERSON * (size - 1)) * 100
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcaEstimate {
    /// Benchmark (second-lowest silver) premium for everyone covered, per year.
    pub benchmark_cents: i64,
    /// Income as a percent of the poverty line.
    pub fpl_percent: f64,
    /// What the household is expected to pay toward the benchmark plan, per year.
    pub expected_cents: i64,
    /// Premium tax credit per year.
    pub credit_cents: i64,
    /// Benchmark premium after the credit, per year.
    pub net_cents: i64,
    /// Net premium per covered person per year, for the plan's "before 65" cost.
    pub net_per_person_cents: i64,
    /// Income at which the credit stops (400% of the poverty line).
    pub cliff_cents: i64,
    /// Under 138% of the poverty line: Medicaid is likely in states that expanded it.
    pub medicaid_likely: bool,
}

/// `ages` are the people needing marketplace cover; `household_size` counts everyone on the
/// tax return; `income_cents` is the year's modified AGI.
pub fn estimate(
    ages: &[i32],
    household_size: i64,
    income_cents: i64,
    benchmark_40_monthly_cents: i64,
) -> Result<AcaEstimate, String> {
    if ages.is_empty() {
        return Err("Add at least one person who needs cover.".into());
    }
    if income_cents < 0 || benchmark_40_monthly_cents <= 0 {
        return Err("Income and premium must be positive.".into());
    }
    let size = household_size.max(ages.len() as i64);
    let base_21 = benchmark_40_monthly_cents as f64 * 12.0 / age_factor(40);
    let benchmark: i64 = ages
        .iter()
        .map(|&a| (base_21 * age_factor(a)).round() as i64)
        .sum();
    let fpl = poverty_line_cents(size);
    let fpl_percent = income_cents as f64 * 100.0 / fpl as f64;
    let (expected, credit) = match applicable_share(fpl_percent) {
        Some(share) => {
            let expected = (income_cents as f64 * share).round() as i64;
            (expected, (benchmark - expected).max(0))
        }
        None => (benchmark, 0),
    };
    let net = benchmark - credit;
    Ok(AcaEstimate {
        benchmark_cents: benchmark,
        fpl_percent: (fpl_percent * 10.0).round() / 10.0,
        expected_cents: expected.min(benchmark),
        credit_cents: credit,
        net_cents: net,
        net_per_person_cents: net / ages.len() as i64,
        cliff_cents: fpl * 4,
        medicaid_likely: fpl_percent < 138.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applicable_share_follows_the_2026_table() {
        let near = |x: f64, want: f64| (applicable_share(x).unwrap() - want).abs() < 1e-9;
        assert!(near(100.0, 0.021));
        assert!(near(175.0, 0.05395));
        assert!(near(350.0, 0.0996));
        assert!(near(400.0, 0.0996));
        assert_eq!(applicable_share(400.1), None);
    }

    #[test]
    fn age_curve_runs_from_one_to_three() {
        assert_eq!(age_factor(21), 1.0);
        assert_eq!(age_factor(40), 1.278);
        assert!((age_factor(62) - 2.857).abs() < 1e-9);
        assert_eq!(age_factor(70), 3.0);
        assert_eq!(age_factor(10), 0.765);
    }

    #[test]
    fn a_couple_at_60_with_modest_income_gets_a_big_credit() {
        // Two people, $50,000 income: 236.4% of the $21,150 poverty line.
        let e = estimate(&[60, 60], 2, 5_000_000, BENCHMARK_40_MONTHLY_CENTS).unwrap();
        let one = (62_500.0 * 12.0 / 1.278 * 2.714_f64).round() as i64;
        assert_eq!(e.benchmark_cents, one * 2);
        assert!(e.fpl_percent > 236.0 && e.fpl_percent < 237.0);
        assert!(e.expected_cents > 390_000 && e.expected_cents < 410_000);
        assert_eq!(e.net_cents, e.expected_cents);
        assert_eq!(e.credit_cents, e.benchmark_cents - e.expected_cents);
        assert_eq!(e.net_per_person_cents, e.net_cents / 2);
        assert!(!e.medicaid_likely);
    }

    #[test]
    fn above_400_percent_there_is_no_credit() {
        let e = estimate(&[60, 60], 2, 9_000_000, BENCHMARK_40_MONTHLY_CENTS).unwrap();
        assert_eq!(e.credit_cents, 0);
        assert_eq!(e.net_cents, e.benchmark_cents);
        assert_eq!(e.cliff_cents, 8_460_000);
    }

    #[test]
    fn very_low_income_points_to_medicaid_and_bad_input_is_refused() {
        assert!(
            estimate(&[50], 1, 1_500_000, BENCHMARK_40_MONTHLY_CENTS)
                .unwrap()
                .medicaid_likely
        );
        assert!(estimate(&[], 1, 1, 1).is_err());
        assert!(estimate(&[50], 1, -1, 1).is_err());
    }
}
