//! Glide path: the share of savings held in stocks falls with age, so the expected return and
//! the ups and downs of each year follow the mix held that year.
//!
//! The plan's return assumptions (real return and volatility) describe a balanced 60/40 mix.
//! With a glide path each year's return is moved by how much a more or less stock-heavy mix is
//! expected to differ from 60/40, and its spread around the expected return is scaled by how much
//! more or less volatile that mix is. So "Cautious" and "Optimistic" still move every year.
use serde::{Deserialize, Serialize};

/// Real (after inflation) long-run figures for the two asset classes. Assumptions, shown to the
/// person and labelled as such: US stocks about 5% a year above inflation with 17% swings, high
/// grade bonds about 1.5% with 6% swings, and little correlation between them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetClasses {
    pub stock_return: f64,
    pub stock_volatility: f64,
    pub bond_return: f64,
    pub bond_volatility: f64,
    pub correlation: f64,
}

impl Default for AssetClasses {
    fn default() -> Self {
        AssetClasses {
            stock_return: 0.05,
            stock_volatility: 0.17,
            bond_return: 0.015,
            bond_volatility: 0.06,
            correlation: 0.1,
        }
    }
}

/// The stock share the plan's own return assumptions describe ("Balanced", 60/40).
pub const REFERENCE_SHARE: f64 = 0.6;

impl AssetClasses {
    /// Expected real return of a mix with `stocks` (0 to 1) in stocks.
    pub fn mean(&self, stocks: f64) -> f64 {
        let s = stocks.clamp(0.0, 1.0);
        s * self.stock_return + (1.0 - s) * self.bond_return
    }

    /// Standard deviation of a mix's yearly real return.
    pub fn volatility(&self, stocks: f64) -> f64 {
        let s = stocks.clamp(0.0, 1.0);
        let b = 1.0 - s;
        let v = s * s * self.stock_volatility.powi(2)
            + b * b * self.bond_volatility.powi(2)
            + 2.0 * s * b * self.correlation * self.stock_volatility * self.bond_volatility;
        v.max(0.0).sqrt()
    }
}

/// Stock share by age: `start_stock` until `start_age`, then a straight line down to
/// `end_stock` at `end_age`, and level after that.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlidePath {
    pub start_stock: f64,
    pub end_stock: f64,
    pub start_age: i32,
    pub end_age: i32,
}

impl GlidePath {
    /// The usual target-date shape: 90% stocks until 20 years before retirement, falling to 40%
    /// ten years into retirement.
    pub fn standard(retire_age: i32) -> GlidePath {
        GlidePath {
            start_stock: 0.9,
            end_stock: 0.4,
            start_age: retire_age - 20,
            end_age: retire_age + 10,
        }
    }

    /// Share in stocks at `age`.
    pub fn stock_share(&self, age: i32) -> f64 {
        let (a, b) = (
            self.start_stock.clamp(0.0, 1.0),
            self.end_stock.clamp(0.0, 1.0),
        );
        if self.end_age <= self.start_age {
            return if age < self.end_age { a } else { b };
        }
        if age <= self.start_age {
            a
        } else if age >= self.end_age {
            b
        } else {
            let t = (age - self.start_age) as f64 / (self.end_age - self.start_age) as f64;
            a + (b - a) * t
        }
    }

    pub fn check(&self) -> Result<(), String> {
        let ok = |x: f64| (0.0..=1.0).contains(&x);
        if !ok(self.start_stock) || !ok(self.end_stock) {
            return Err("Stock shares should be between 0 and 100 percent.".into());
        }
        if self.end_age < self.start_age {
            return Err("The glide path should end at or after the age it starts falling.".into());
        }
        if !(0..=120).contains(&self.start_age) || !(0..=120).contains(&self.end_age) {
            return Err("Glide path ages should be between 0 and 120.".into());
        }
        Ok(())
    }
}

/// A glide path inside a plan. `ref_return` and `ref_volatility` are the plan's own return
/// assumptions (what a 60/40 mix earns), filled in when the assumptions are resolved.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Glide {
    pub path: GlidePath,
    #[serde(default)]
    pub classes: AssetClasses,
    pub ref_return: f64,
    pub ref_volatility: f64,
}

impl Glide {
    pub fn new(path: GlidePath) -> Glide {
        Glide {
            path,
            classes: AssetClasses::default(),
            ref_return: 0.04,
            ref_volatility: 0.11,
        }
    }

    /// Expected real return in a year when the primary person is `age`.
    pub fn expected(&self, age: i32) -> f64 {
        let s = self.path.stock_share(age);
        self.ref_return + self.classes.mean(s) - self.classes.mean(REFERENCE_SHARE)
    }

    /// Volatility in a year when the primary person is `age`.
    pub fn volatility(&self, age: i32) -> f64 {
        self.ref_volatility * self.scale(age)
    }

    fn scale(&self, age: i32) -> f64 {
        let reference = self.classes.volatility(REFERENCE_SHARE);
        if reference <= 0.0 {
            1.0
        } else {
            self.classes.volatility(self.path.stock_share(age)) / reference
        }
    }

    /// Turn a return drawn for the plan's 60/40 assumption into the return of the mix held at
    /// `age`: shift the expected part, scale the surprise.
    pub fn adjust(&self, age: i32, r: f64) -> f64 {
        (self.expected(age) + (r - self.ref_return) * self.scale(age)).max(-0.95)
    }
}

/// One year of a glide path, for the chart.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GlideYear {
    pub year: i32,
    pub age: i32,
    pub stock_share: f64,
    pub expected_return: f64,
    pub volatility: f64,
}

/// Year by year mix, expected return and volatility from `first_year` (when the primary person
/// is `age_then`) through `last_age`.
pub fn timeline(g: &Glide, first_year: i32, age_then: i32, last_age: i32) -> Vec<GlideYear> {
    (age_then..=last_age.max(age_then))
        .map(|age| GlideYear {
            year: first_year + (age - age_then),
            age,
            stock_share: g.path.stock_share(age),
            expected_return: g.expected(age),
            volatility: g.volatility(age),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_path_falls_from_ninety_to_forty() {
        let p = GlidePath::standard(65);
        assert_eq!(p.stock_share(30), 0.9);
        assert_eq!(p.stock_share(45), 0.9);
        assert!((p.stock_share(60) - 0.65).abs() < 1e-9);
        assert_eq!(p.stock_share(75), 0.4);
        assert_eq!(p.stock_share(95), 0.4);
        // Never rises along the way.
        let shares: Vec<f64> = (20..100).map(|a| p.stock_share(a)).collect();
        assert!(shares.windows(2).all(|w| w[1] <= w[0] + 1e-12));
    }

    #[test]
    fn a_sixty_forty_year_matches_the_plan_assumption() {
        let g = Glide::new(GlidePath {
            start_stock: 0.6,
            end_stock: 0.6,
            start_age: 50,
            end_age: 60,
        });
        for r in [-0.3, 0.0, 0.04, 0.2] {
            assert!((g.adjust(55, r) - r).abs() < 1e-12);
        }
    }

    #[test]
    fn more_stocks_mean_more_return_and_wider_swings() {
        let g = Glide::new(GlidePath::standard(65));
        assert!(g.expected(40) > g.ref_return);
        assert!(g.expected(80) < g.ref_return);
        assert!(g.volatility(40) > g.volatility(80));
        // A bad year hurts more at 90% stocks than at 40%.
        assert!(g.adjust(40, -0.2) < g.adjust(80, -0.2));
        // An average year is just the expected return for that mix.
        assert!((g.adjust(40, g.ref_return) - g.expected(40)).abs() < 1e-12);
    }

    #[test]
    fn mix_volatility_sits_between_bonds_and_stocks() {
        let c = AssetClasses::default();
        assert!((c.volatility(1.0) - 0.17).abs() < 1e-12);
        assert!((c.volatility(0.0) - 0.06).abs() < 1e-12);
        let v = c.volatility(0.6);
        assert!(v > 0.06 && v < 0.17);
    }

    #[test]
    fn timeline_has_one_row_per_age() {
        let g = Glide::new(GlidePath::standard(65));
        let t = timeline(&g, 2026, 50, 95);
        assert_eq!(t.len(), 46);
        assert_eq!(t[0].year, 2026);
        assert_eq!(t.last().unwrap().age, 95);
    }

    #[test]
    fn checks_reject_bad_paths() {
        let mut p = GlidePath::standard(65);
        assert!(p.check().is_ok());
        p.start_stock = 1.2;
        assert!(p.check().is_err());
        let mut p = GlidePath::standard(65);
        p.end_age = 30;
        assert!(p.check().is_err());
    }
}
