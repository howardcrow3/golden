//! Stock option grants (ISO and NSO): what vests when, what the spread is worth, and the AMT
//! that exercising and holding incentive options can bring. Figures are estimates, not tax
//! advice.
//!
//! Vesting follows the common pattern: nothing until the cliff, then the cliff's share at once,
//! then an equal slice each month until the end. Shares are whole, rounded down on the way and
//! settled in the last month, so the slices always add up to the grant.
use crate::tax::{FederalInput, FederalTaxYear, FilingStatus};
use fin_core::Money;
use fin_core::{Datelike, Months, NaiveDate};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OptionKind {
    /// Incentive stock options: no regular income at exercise, but the spread counts for AMT.
    Iso,
    /// Non-qualified options: the spread at exercise is wage income.
    Nso,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionGrant {
    pub name: String,
    pub kind: OptionKind,
    pub shares: i64,
    pub strike_cents: i64,
    /// YYYY-MM-DD.
    pub grant_date: String,
    #[serde(default = "default_cliff")]
    pub cliff_months: u32,
    #[serde(default = "default_vest")]
    pub vest_months: u32,
    /// Shares already exercised; they no longer count as options.
    #[serde(default)]
    pub exercised: i64,
}

fn default_cliff() -> u32 {
    12
}
fn default_vest() -> u32 {
    48
}

impl OptionGrant {
    pub fn validate(&self) -> Result<NaiveDate, String> {
        if self.name.trim().is_empty() {
            return Err("Give the grant a name, such as \"Acme 2025 ISO\".".into());
        }
        if self.shares <= 0 || self.shares > 100_000_000 {
            return Err("Enter how many shares the grant has.".into());
        }
        if self.strike_cents < 0 || self.strike_cents > 100_000_000 {
            return Err("Enter the strike (exercise) price per share.".into());
        }
        if self.vest_months == 0 || self.vest_months > 120 || self.cliff_months > self.vest_months {
            return Err(
                "Vesting must run 1 to 120 months, with the cliff no longer than that.".into(),
            );
        }
        if self.exercised < 0 || self.exercised > self.shares {
            return Err("Exercised shares can't be more than the grant.".into());
        }
        NaiveDate::parse_from_str(&self.grant_date, "%Y-%m-%d")
            .map_err(|_| "Enter the grant date as YYYY-MM-DD.".to_string())
    }
}

fn add_months(d: NaiveDate, m: u32) -> NaiveDate {
    d.checked_add_months(Months::new(m)).unwrap_or(d)
}

/// Each vest: its date and how many shares vest then.
pub fn vests(g: &OptionGrant) -> Result<Vec<(NaiveDate, i64)>, String> {
    let start = g.validate()?;
    let mut out = vec![];
    let mut done = 0i64;
    let first = g.cliff_months.max(1);
    for m in first..=g.vest_months {
        let total = if m == g.vest_months {
            g.shares
        } else {
            (g.shares as i128 * m as i128 / g.vest_months as i128) as i64
        };
        if total > done {
            out.push((add_months(start, m), total - done));
            done = total;
        }
    }
    Ok(out)
}

/// Shares vested on `day`.
pub fn vested_by(g: &OptionGrant, day: NaiveDate) -> Result<i64, String> {
    Ok(vests(g)?
        .iter()
        .filter(|(d, _)| *d <= day)
        .map(|(_, n)| n)
        .sum())
}

/// Shares vesting in each calendar year from `from_year` on.
pub fn by_year(g: &OptionGrant, from_year: i32) -> Result<Vec<(i32, i64)>, String> {
    let mut out: Vec<(i32, i64)> = vec![];
    for (d, n) in vests(g)? {
        if d.year() < from_year {
            continue;
        }
        match out.last_mut() {
            Some((y, s)) if *y == d.year() => *s += n,
            _ => out.push((d.year(), n)),
        }
    }
    Ok(out)
}

/// The spread on `shares` at `price_cents`: what exercising would be worth above the strike.
pub fn spread_cents(g: &OptionGrant, shares: i64, price_cents: i64) -> i64 {
    shares.saturating_mul((price_cents - g.strike_cents).max(0))
}

/// AMT owed on top of regular tax if `iso_spread_cents` of ISO spread is exercised and held in a
/// year with `wages_cents` of wages and the standard deduction.
pub fn amt_cents(fs: FilingStatus, wages_cents: i64, iso_spread_cents: i64) -> i64 {
    let y = FederalTaxYear::y2026();
    let input = FederalInput {
        ordinary_income: Money::from_cents(wages_cents),
        wages: Money::from_cents(wages_cents),
        ..Default::default()
    };
    let r = y.income_tax(fs, input);
    y.amt(fs, &input, &r, Money::from_cents(iso_spread_cents.max(0)))
        .cents()
}

/// The largest ISO spread that adds no AMT at these wages, to the nearest $100.
pub fn amt_free_spread_cents(fs: FilingStatus, wages_cents: i64) -> i64 {
    if amt_cents(fs, wages_cents, 0) > 0 {
        return 0;
    }
    let (mut lo, mut hi) = (0i64, 1_000_000_000i64); // $0 to $10M
    if amt_cents(fs, wages_cents, hi) == 0 {
        return hi;
    }
    while hi - lo > 10_000 {
        let mid = lo + (hi - lo) / 2;
        if amt_cents(fs, wages_cents, mid) == 0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo / 10_000 * 10_000
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grant() -> OptionGrant {
        OptionGrant {
            name: "Acme ISO".into(),
            kind: OptionKind::Iso,
            shares: 4_800,
            strike_cents: 200,
            grant_date: "2025-03-15".into(),
            cliff_months: 12,
            vest_months: 48,
            exercised: 0,
        }
    }

    #[test]
    fn a_four_year_grant_with_a_cliff_vests_a_quarter_then_monthly() {
        let v = vests(&grant()).unwrap();
        assert_eq!(v[0], (NaiveDate::from_ymd_opt(2026, 3, 15).unwrap(), 1_200));
        assert_eq!(v[1].1, 100);
        assert_eq!(v.len(), 37);
        assert_eq!(v.iter().map(|x| x.1).sum::<i64>(), 4_800);
        assert_eq!(
            v.last().unwrap().0,
            NaiveDate::from_ymd_opt(2029, 3, 15).unwrap()
        );
    }

    #[test]
    fn odd_share_counts_still_add_up() {
        let g = OptionGrant {
            shares: 1_001,
            cliff_months: 0,
            vest_months: 36,
            ..grant()
        };
        let v = vests(&g).unwrap();
        assert_eq!(v.iter().map(|x| x.1).sum::<i64>(), 1_001);
        assert!(v.iter().all(|x| x.1 > 0));
    }

    #[test]
    fn vests_group_by_year() {
        let y = by_year(&grant(), 2026).unwrap();
        // 2026: the cliff (1,200) plus April to December (9 × 100).
        assert_eq!(y[0], (2026, 2_100));
        assert_eq!(y.iter().map(|x| x.1).sum::<i64>(), 4_800);
        assert_eq!(
            vested_by(&grant(), NaiveDate::from_ymd_opt(2026, 5, 1).unwrap()).unwrap(),
            1_300
        );
    }

    #[test]
    fn spread_is_never_negative() {
        assert_eq!(spread_cents(&grant(), 100, 1_200), 100_000);
        assert_eq!(spread_cents(&grant(), 100, 100), 0);
    }

    #[test]
    fn amt_starts_once_the_spread_is_large_enough() {
        let fs = FilingStatus::Single;
        assert_eq!(amt_cents(fs, 15_000_000, 0), 0);
        let room = amt_free_spread_cents(fs, 15_000_000);
        assert!(room > 0, "some room at $150k");
        assert_eq!(amt_cents(fs, 15_000_000, room), 0);
        assert!(amt_cents(fs, 15_000_000, room + 1_000_000) > 0);
        // About $35,000 of room for a single filer earning $150,000 in 2026.
        assert!((3_000_000..4_000_000).contains(&room), "{room}");
    }

    #[test]
    fn bad_grants_are_refused() {
        assert!(OptionGrant {
            shares: 0,
            ..grant()
        }
        .validate()
        .is_err());
        assert!(OptionGrant {
            cliff_months: 60,
            ..grant()
        }
        .validate()
        .is_err());
        assert!(OptionGrant {
            grant_date: "March".into(),
            ..grant()
        }
        .validate()
        .is_err());
        assert!(OptionGrant {
            exercised: 9_999,
            ..grant()
        }
        .validate()
        .is_err());
    }
}
