//! One-call household tax estimate used by the app's quick calculators.
use crate::tax::{FederalInput, FederalTaxYear, FilingStatus, StateTaxYear};
use fin_core::Money;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaxRequest {
    pub wages_cents: i64,
    pub filing: FilingStatus,
    pub state: String,
    /// Net short-term and long-term capital gains (a loss is negative), as a 1099-B shows them.
    #[serde(default)]
    pub short_term_gains_cents: i64,
    #[serde(default)]
    pub long_term_gains_cents: i64,
    /// Itemized deductions from the home, for a year: deductible mortgage interest (already
    /// limited to the loan cap), PMI (its income phase-out is applied here), property tax (with
    /// the state income tax, under the SALT cap), and anything else itemized.
    #[serde(default)]
    pub mortgage_interest_cents: i64,
    #[serde(default)]
    pub pmi_cents: i64,
    #[serde(default)]
    pub property_tax_cents: i64,
    #[serde(default)]
    pub other_itemized_cents: i64,
}

/// Net short- and long-term gains the way Schedule D does: a loss in one offsets a gain in the
/// other, and a net loss comes off ordinary income only up to $3,000 ($1,500 married filing
/// separately). Returns (ordinary income change, long-term gains taxed at the lower rates).
pub fn net_gains(short: i64, long: i64, filing: FilingStatus) -> (i64, i64) {
    let total = short + long;
    if total < 0 {
        let cap = if filing == FilingStatus::MarriedSeparate {
            150_000
        } else {
            300_000
        };
        return (total.max(-cap), 0);
    }
    if long <= 0 {
        // Short-term gain left after the long-term loss.
        return (total, 0);
    }
    if short < 0 {
        return (0, total);
    }
    (short, long)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaxEstimate {
    pub federal_cents: i64,
    pub state_cents: i64,
    pub fica_cents: i64,
    pub total_cents: i64,
    pub effective_rate: f64,
    pub marginal_rate: f64,
    pub state_is_estimate: bool,
    /// Itemized deductions worked out, and whether they beat the standard deduction.
    #[serde(default)]
    pub itemized_cents: i64,
    #[serde(default)]
    pub itemizes: bool,
}

pub fn estimate(req: &TaxRequest) -> Result<TaxEstimate, String> {
    let wages = Money::from_cents(req.wages_cents);
    let fed = FederalTaxYear::y2026();
    let states = StateTaxYear::y2026();
    let (ordinary_gains, long_term) = net_gains(
        req.short_term_gains_cents,
        req.long_term_gains_cents,
        req.filing,
    );
    let gains = Money::from_cents(ordinary_gains.max(0) + long_term);
    let input = |itemized: Money, salt: Money| FederalInput {
        ordinary_income: wages + Money::from_cents(ordinary_gains),
        long_term_gains: Money::from_cents(long_term),
        wages,
        other_investment_income: Money::from_cents(ordinary_gains.max(0)),
        itemized,
        salt_in_itemized: salt,
        ..Default::default()
    };
    let mut r = fed.income_tax(req.filing, input(Money::ZERO, Money::ZERO));
    // Itemizing: worked out from the AGI the standard deduction gave (itemizing doesn't move AGI).
    let home = req.mortgage_interest_cents
        + req.pmi_cents
        + req.property_tax_cents
        + req.other_itemized_cents;
    let mut itemized = Money::ZERO;
    let mut itemizes = false;
    if home > 0 {
        let mfs = req.filing == FilingStatus::MarriedSeparate;
        let state_tax = states
            .income_tax(&req.state, req.filing, r.agi)
            .unwrap_or(Money::ZERO);
        let salt = crate::tax::federal::salt_deduction(
            req.filing,
            r.agi,
            state_tax + Money::from_cents(req.property_tax_cents.max(0)),
        );
        itemized = Money::from_cents(
            req.mortgage_interest_cents.max(0)
                + crate::mortgage::deductible_pmi(req.pmi_cents.max(0), r.agi.cents(), mfs)
                + req.other_itemized_cents.max(0),
        ) + salt;
        let with = fed.income_tax(req.filing, input(itemized, salt));
        if with.income_tax < r.income_tax {
            r = with;
            itemizes = true;
        }
    }
    let income = wages + gains;
    let state = states
        .income_tax(&req.state, req.filing, r.agi)
        .ok_or_else(|| format!("unknown state {}", req.state))?;
    let fica = fed.fica_for_wages(req.filing, wages);
    let total = r.income_tax + state + fica;
    Ok(TaxEstimate {
        federal_cents: r.income_tax.cents(),
        state_cents: state.cents(),
        fica_cents: fica.cents(),
        total_cents: total.cents(),
        effective_rate: if income.cents() <= 0 {
            0.0
        } else {
            total.cents() as f64 / income.cents() as f64
        },
        marginal_rate: r.marginal_rate,
        state_is_estimate: states
            .rules(&req.state)
            .map(|s| s.approximate)
            .unwrap_or(false),
        itemized_cents: itemized.cents(),
        itemizes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(c: i64, fs: FilingStatus, s: &str) -> TaxRequest {
        TaxRequest {
            wages_cents: c,
            filing: fs,
            state: s.into(),
            short_term_gains_cents: 0,
            long_term_gains_cents: 0,
            mortgage_interest_cents: 0,
            pmi_cents: 0,
            property_tax_cents: 0,
            other_itemized_cents: 0,
        }
    }

    #[test]
    fn mortgage_interest_and_property_tax_itemize_when_bigger() {
        let base = estimate(&req(20_000_000, FilingStatus::MarriedJoint, "TX")).unwrap();
        assert!(!base.itemizes);
        // $18k interest + $8k property tax: $26k, below the $32,200 joint standard deduction.
        let mut r = req(20_000_000, FilingStatus::MarriedJoint, "TX");
        r.mortgage_interest_cents = 1_800_000;
        r.property_tax_cents = 800_000;
        let small = estimate(&r).unwrap();
        assert!(!small.itemizes);
        assert_eq!(small.federal_cents, base.federal_cents);
        // $30k interest + $8k tax itemizes and lowers the federal tax.
        r.mortgage_interest_cents = 3_000_000;
        let big = estimate(&r).unwrap();
        assert!(big.itemizes);
        assert_eq!(big.itemized_cents, 3_800_000);
        assert!(big.federal_cents < base.federal_cents);
    }

    #[test]
    fn property_tax_shares_the_salt_cap_with_state_income_tax() {
        let mut r = req(30_000_000, FilingStatus::MarriedJoint, "CA");
        r.mortgage_interest_cents = 3_000_000;
        r.property_tax_cents = 3_000_000;
        let e = estimate(&r).unwrap();
        // SALT is capped at $40,400 for 2026, so $30k interest + $40,400 at most.
        assert_eq!(e.itemized_cents, 3_000_000 + 4_040_000);
    }

    #[test]
    fn gains_net_like_schedule_d() {
        let s = FilingStatus::Single;
        assert_eq!(net_gains(100_000, 500_000, s), (100_000, 500_000));
        assert_eq!(net_gains(-100_000, 500_000, s), (0, 400_000));
        assert_eq!(net_gains(500_000, -100_000, s), (400_000, 0));
        assert_eq!(net_gains(-1_000_000, 200_000, s), (-300_000, 0));
        assert_eq!(
            net_gains(-1_000_000, 0, FilingStatus::MarriedSeparate),
            (-150_000, 0)
        );
    }

    #[test]
    fn long_term_gains_are_taxed_at_the_lower_rates() {
        let wages = estimate(&req(10_000_000, FilingStatus::Single, "TX")).unwrap();
        let mut r = req(10_000_000, FilingStatus::Single, "TX");
        r.long_term_gains_cents = 1_000_000;
        let lt = estimate(&r).unwrap();
        // $10,000 of long-term gain at 15%, and no FICA on it.
        assert_eq!(lt.federal_cents - wages.federal_cents, 150_000);
        assert_eq!(lt.fica_cents, wages.fica_cents);
        let mut r = req(10_000_000, FilingStatus::Single, "TX");
        r.short_term_gains_cents = 1_000_000;
        let st = estimate(&r).unwrap();
        assert_eq!(st.federal_cents - wages.federal_cents, 220_000);
    }

    #[test]
    fn texas_single_100k() {
        let e = estimate(&req(10_000_000, FilingStatus::Single, "TX")).unwrap();
        assert_eq!(e.state_cents, 0);
        assert_eq!(e.federal_cents, 124_000 + 456_000 + 737_000);
        assert_eq!(e.fica_cents, 765_000);
        assert_eq!(e.total_cents, e.federal_cents + e.fica_cents);
        assert!(!e.state_is_estimate);
    }

    #[test]
    fn unknown_state_is_an_error() {
        assert!(estimate(&req(1, FilingStatus::Single, "ZZ")).is_err());
    }

    #[test]
    fn approximate_state_flagged() {
        assert!(
            estimate(&req(5_000_000, FilingStatus::Single, "NY"))
                .unwrap()
                .state_is_estimate
        );
    }

    #[test]
    fn zero_wages_zero_rate() {
        let e = estimate(&req(0, FilingStatus::Single, "CA")).unwrap();
        assert_eq!((e.total_cents, e.effective_rate), (0, 0.0));
    }

    #[test]
    fn request_deserializes_from_ui_json() {
        let r: TaxRequest = serde_json::from_str(
            r#"{"wagesCents": 9000000, "filing": "married_joint", "state": "NY"}"#,
        )
        .unwrap();
        assert_eq!(r.filing, FilingStatus::MarriedJoint);
        let e = estimate(&r).unwrap();
        let json = serde_json::to_value(&e).unwrap();
        assert!(json["effectiveRate"].as_f64().unwrap() > 0.1);
    }

    #[test]
    fn california_costs_more_than_texas() {
        let ca = estimate(&req(15_000_000, FilingStatus::Single, "CA")).unwrap();
        let tx = estimate(&req(15_000_000, FilingStatus::Single, "TX")).unwrap();
        assert!(ca.total_cents > tx.total_cents);
        assert_eq!(ca.federal_cents, tx.federal_cents);
    }
}
