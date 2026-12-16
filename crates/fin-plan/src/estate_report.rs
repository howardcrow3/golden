//! The estate report: what an estate holds in a given year, where each dollar goes (heirs,
//! charity, taxes and costs) and how much each heir keeps. Today's dollars throughout.
//!
//! Educational estimates, not legal or tax advice. The rules modelled, with their sources:
//! - Federal estate tax: $15,000,000 exemption per person in 2026 (Public Law 119-21, indexed
//!   from 2027), 40% on the taxable estate above it (IRC 2001(c), 2010). Above the exemption
//!   every dollar is in the 40% bracket, so a flat 40% on the excess is exact. A couple is
//!   assumed to use both exemptions (portability, IRC 2010(c)(4)).
//! - Deductions: debts, the final income tax return, administration and selling costs (IRC
//!   2053), gifts to charity (2055) and state death taxes (2058).
//! - State estate and inheritance taxes: Tax Foundation, "Estate and Inheritance Taxes by State,
//!   2026" (rates and exemptions as of October 1, 2026). State brackets are approximated, see
//!   `state_estate_tax`.
//! - Inherited pre-tax accounts: most heirs must empty them within ten years (SECURE Act,
//!   IRC 401(a)(9)(H)), so the income is taxed at the heir's own rate. Roth money passes tax
//!   free. Taxable investments and real assets get a stepped-up basis (IRC 1014), so the gain
//!   built up before death is never taxed.
use crate::projection::Accounts;
use crate::tax::FilingStatus;
use fin_core::Money;
use serde::Serialize;

/// The asset kinds an estate is split into, in the order the report shows them.
pub const ASSETS: [&str; 5] = ["deferred", "taxable", "roth", "real", "cash"];

#[derive(Debug, Clone, PartialEq)]
pub struct Heir {
    pub name: String,
    /// Relative share; shares are normalized so they need not add up to 1.
    pub share: f64,
    /// A child, grandchild or other descendant (states tax them lightly or not at all).
    pub lineal: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EstateInput {
    pub year: i32,
    pub filing: FilingStatus,
    /// Two-letter state of residence in that year.
    pub state: String,
    pub accounts: Accounts,
    /// Home and other property, at market value.
    pub real_assets: Money,
    /// Mortgages and other debts still owed.
    pub debts: Money,
    /// Income tax owed on the final return (the year of death).
    pub final_income_tax: Money,
    /// Share of the gross estate left to charity (0 to 1).
    pub charity_share: f64,
    pub heirs: Vec<Heir>,
    /// The heirs' rate on income from inherited pre-tax accounts.
    pub heir_rate: f64,
    /// Probate, legal and executor costs as a share of the assets that pass through the will
    /// (everything except retirement accounts, which pass by beneficiary form).
    pub admin_rate: f64,
    /// Agent and closing costs if real assets are sold to settle the estate (0 to keep them).
    pub selling_rate: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    /// An asset kind from `ASSETS`.
    pub from: String,
    /// "heirs", "charity", "heirIncomeTax", "federalTax", "stateTax", "inheritanceTax",
    /// "admin", "selling", "debts" or "finalReturn".
    pub to: String,
    pub cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeirResult {
    pub name: String,
    /// The normalized share, in basis points.
    pub share_bp: i64,
    /// What the heir inherits before their own taxes.
    pub inherited_cents: i64,
    pub inheritance_tax_cents: i64,
    pub income_tax_cents: i64,
    pub net_cents: i64,
    /// Inherited pre-tax money to take out each year to empty it within ten years.
    pub ira_per_year_cents: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EstateReport {
    pub year: i32,
    pub state: String,
    pub gross_cents: i64,
    /// Gross estate per `ASSETS`.
    pub assets: Vec<i64>,
    pub debts_cents: i64,
    pub final_return_cents: i64,
    pub admin_cents: i64,
    pub selling_cents: i64,
    pub charity_cents: i64,
    /// The part of the gift that came from pre-tax accounts.
    pub charity_from_deferred_cents: i64,
    /// Income tax heirs would have paid on that pre-tax money.
    pub giving_tax_saved_cents: i64,
    pub federal_exemption_cents: i64,
    pub federal_tax_cents: i64,
    pub state_tax_cents: i64,
    /// Whether the state's estate tax exemption was lost to New York's cliff.
    pub state_cliff: bool,
    pub inheritance_tax_cents: i64,
    pub heir_income_tax_cents: i64,
    /// Every tax and cost, debts included.
    pub drag_cents: i64,
    pub heirs_cents: i64,
    /// What reaches heirs and charity.
    pub net_legacy_cents: i64,
    /// Heirs' net as a share of what was meant for them (the estate less the gift to charity).
    pub heirs_share_of_intended: f64,
    /// Untaxed gain in taxable investments wiped out by the stepped-up basis.
    pub step_up_gain_cents: i64,
    /// Roth money reaching heirs, free of income tax.
    pub roth_to_heirs_cents: i64,
    pub heirs: Vec<HeirResult>,
    pub links: Vec<Link>,
    /// Which rules were approximated for this estate, for the notes under the report.
    pub notes: Vec<String>,
}

pub const FEDERAL_EXEMPTION_PER_PERSON: i64 = crate::estate::EXEMPTION_PER_PERSON;
pub const FEDERAL_RATE: f64 = crate::estate::ESTATE_RATE;
pub const DEFAULT_ADMIN_RATE: f64 = 0.02;
pub const DEFAULT_SELLING_RATE: f64 = 0.06;

/// A state estate tax: no tax up to `exemption`, then a rate that climbs from `low` to `high`,
/// reaching `high` at `top_from` (estate size). Flat states have `low == high`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StateEstateTax {
    pub state: &'static str,
    pub exemption: i64,
    pub low: f64,
    pub high: f64,
    pub top_from: i64,
    /// New York: an estate more than 5% over the exemption loses it and is taxed from the
    /// first dollar.
    pub cliff: bool,
}

/// 2026 state estate taxes (Tax Foundation table as of October 1, 2026). `top_from` is where the
/// state's top bracket starts: Hawaii $10M, Washington $9M, Minnesota and New York $10.1M,
/// Maine $6M over the exemption, Oregon $9.5M, the states on the old federal credit table
/// (Illinois, Maryland, Massachusetts, Rhode Island, DC) $10.04M.
pub const STATE_ESTATE_TAX: [StateEstateTax; 13] = [
    st("CT", 15_000_000, 0.12, 0.12, 15_000_000, false),
    st("DC", 4_988_400, 0.112, 0.16, 10_040_000, false),
    st("HI", 5_490_000, 0.10, 0.20, 10_000_000, false),
    st("IL", 4_000_000, 0.008, 0.16, 10_040_000, false),
    st("MA", 2_000_000, 0.008, 0.16, 10_040_000, false),
    st("MD", 5_000_000, 0.008, 0.16, 10_040_000, false),
    st("ME", 7_160_000, 0.08, 0.12, 13_160_000, false),
    st("MN", 3_000_000, 0.13, 0.16, 10_100_000, false),
    st("NY", 7_350_000, 0.0306, 0.16, 10_100_000, true),
    st("OR", 1_000_000, 0.10, 0.16, 9_500_000, false),
    st("RI", 1_838_056, 0.008, 0.16, 10_040_000, false),
    st("VT", 5_000_000, 0.16, 0.16, 5_000_000, false),
    st("WA", 3_000_000, 0.10, 0.20, 9_000_000, false),
];

const fn st(
    state: &'static str,
    exemption: i64,
    low: f64,
    high: f64,
    top_from: i64,
    cliff: bool,
) -> StateEstateTax {
    StateEstateTax {
        state,
        exemption,
        low,
        high,
        top_from,
        cliff,
    }
}

pub fn state_rules(state: &str) -> Option<&'static StateEstateTax> {
    let s = state.trim().to_ascii_uppercase();
    STATE_ESTATE_TAX.iter().find(|t| t.state == s)
}

/// Tax on `excess` dollars over the starting point when the rate climbs evenly from `low` to
/// `high` over `span` dollars, then stays at `high`.
fn climbing(excess: f64, span: f64, low: f64, high: f64) -> f64 {
    if excess <= 0.0 {
        return 0.0;
    }
    if span <= 0.0 || low == high {
        return excess * high;
    }
    if excess <= span {
        excess * low + (high - low) * excess * excess / (2.0 * span)
    } else {
        span * (low + high) / 2.0 + (excess - span) * high
    }
}

/// A state's estate tax on the taxable estate, and whether New York's cliff applied.
/// Approximation: the real tables step through brackets (and several states compute the tax on
/// the whole estate less a credit); here the rate climbs smoothly from the lowest to the top
/// rate, which lands within a few percent of the tables. A couple is not given two state
/// exemptions: most states have no portability.
pub fn state_estate_tax(state: &str, taxable: Money) -> (Money, bool) {
    let Some(t) = state_rules(state) else {
        return (Money::ZERO, false);
    };
    let base = taxable.cents() as f64 / 100.0;
    let ex = t.exemption as f64;
    if base <= ex {
        return (Money::ZERO, false);
    }
    let (start, cliff) = if t.cliff && base > ex * 1.05 {
        (0.0, true)
    } else {
        (ex, false)
    };
    let span = (t.top_from as f64 - start).max(0.0);
    let tax = climbing(base - start, span, t.low, t.high);
    // Some states cap the tax (Connecticut at $15 million).
    let tax = if t.state == "CT" {
        tax.min(15_000_000.0)
    } else {
        tax
    };
    (Money::from_cents((tax * 100.0).round() as i64), cliff)
}

/// Inheritance tax one heir pays on `amount`. Spouses never pay. Children and other lineal
/// heirs pay only in Pennsylvania (4.5%) and Nebraska (1% above $100,000); Kentucky, New Jersey
/// and Maryland exempt them. Other heirs: Pennsylvania and New Jersey 15%, Kentucky and
/// Maryland 10%, Nebraska 15% above $25,000 (middle of each state's range for non-relatives).
pub fn inheritance_tax(state: &str, amount: Money, lineal: bool) -> Money {
    let s = state.trim().to_ascii_uppercase();
    let a = amount.max(Money::ZERO);
    let over = |floor: i64| (a - Money::from_dollars(floor)).max(Money::ZERO);
    match (s.as_str(), lineal) {
        ("PA", true) => a.mul_rate(0.045),
        ("NE", true) => over(100_000).mul_rate(0.01),
        ("PA", false) | ("NJ", false) => a.mul_rate(0.15),
        ("KY", false) | ("MD", false) => over(1_000).mul_rate(0.10),
        ("NE", false) => over(25_000).mul_rate(0.15),
        _ => Money::ZERO,
    }
}

pub fn has_inheritance_tax(state: &str) -> bool {
    matches!(
        state.trim().to_ascii_uppercase().as_str(),
        "PA" | "NE" | "NJ" | "KY" | "MD"
    )
}

pub fn federal_exemption(fs: FilingStatus) -> Money {
    crate::estate::exemption(fs)
}

/// What is left of each asset kind as costs are taken out.
struct Pots {
    left: [i64; 5],
    links: Vec<Link>,
}

impl Pots {
    /// Take `amount` from the pots in the given order of preference.
    fn take(&mut self, to: &str, amount: Money, order: &[usize]) -> Money {
        let mut want = amount.cents().max(0);
        let mut got = 0;
        for &i in order {
            let t = want.min(self.left[i]);
            if t > 0 {
                self.left[i] -= t;
                want -= t;
                got += t;
                self.add(i, to, t);
            }
        }
        Money::from_cents(got)
    }

    /// Take `amount` from every pot in proportion to what is left.
    fn take_even(&mut self, to: &str, amount: Money) -> Money {
        let total: i64 = self.left.iter().sum();
        let want = amount.cents().clamp(0, total);
        if want == 0 {
            return Money::ZERO;
        }
        let weights: Vec<u64> = self.left.iter().map(|&c| c as u64).collect();
        let parts = Money::from_cents(want).allocate(&weights);
        for (i, p) in parts.iter().enumerate() {
            let c = p.cents().min(self.left[i]);
            if c > 0 {
                self.left[i] -= c;
                self.add(i, to, c);
            }
        }
        Money::from_cents(want)
    }

    fn add(&mut self, from: usize, to: &str, cents: i64) {
        if let Some(l) = self
            .links
            .iter_mut()
            .find(|l| l.from == ASSETS[from] && l.to == to)
        {
            l.cents += cents;
        } else {
            self.links.push(Link {
                from: ASSETS[from].into(),
                to: to.into(),
                cents,
            });
        }
    }
}

const DEFERRED: usize = 0;
const TAXABLE: usize = 1;
const ROTH: usize = 2;
const REAL: usize = 3;
const CASH: usize = 4;

/// Settle the estate.
pub fn settle(input: &EstateInput) -> EstateReport {
    let pos = |m: Money| m.max(Money::ZERO);
    let a = &input.accounts;
    let assets = [
        pos(a.traditional),
        pos(a.taxable),
        pos(a.roth),
        pos(input.real_assets),
        pos(a.cash),
    ];
    let gross: Money = assets.iter().copied().sum();
    let mut pots = Pots {
        left: assets.map(|m| m.cents()),
        links: vec![],
    };
    let mut notes: Vec<String> = vec![];

    // Bills first: cash, then taxable investments, then the rest.
    let bill_order = [CASH, TAXABLE, REAL, ROTH, DEFERRED];
    let selling = pots.take(
        "selling",
        assets[REAL].mul_rate(input.selling_rate.clamp(0.0, 0.2)),
        &[REAL],
    );
    let debts = pots.take("debts", pos(input.debts), &bill_order);
    if debts < pos(input.debts) {
        notes.push(
            "The estate does not cover every debt; what is left unpaid is not passed on to heirs."
                .into(),
        );
    }
    let final_return = pots.take("finalReturn", pos(input.final_income_tax), &bill_order);
    let probate = assets[TAXABLE] + assets[REAL] + assets[CASH];
    let admin = pots.take(
        "admin",
        probate.mul_rate(input.admin_rate.clamp(0.0, 0.2)),
        &bill_order,
    );

    // Charity: pre-tax money first, since a charity pays no income tax on it.
    let charity_order = [DEFERRED, TAXABLE, CASH, REAL, ROTH];
    let charity = pots.take(
        "charity",
        gross.mul_rate(input.charity_share.clamp(0.0, 1.0)),
        &charity_order,
    );
    let charity_from_deferred = Money::from_cents(
        pots.links
            .iter()
            .filter(|l| l.from == "deferred" && l.to == "charity")
            .map(|l| l.cents)
            .sum(),
    );

    // Estate taxes on what is left, shared by every kind of asset.
    let base = Money::from_cents(pots.left.iter().sum());
    let (state_tax, cliff) = state_estate_tax(&input.state, base);
    let state_tax = pots.take_even("stateTax", state_tax);
    let exemption = federal_exemption(input.filing);
    let federal = (base - state_tax - exemption)
        .max(Money::ZERO)
        .mul_rate(FEDERAL_RATE);
    let federal = pots.take_even("federalTax", federal);

    // Split what is left among the heirs.
    let mut heirs: Vec<Heir> = input
        .heirs
        .iter()
        .filter(|h| h.share > 0.0)
        .cloned()
        .collect();
    if heirs.is_empty() {
        heirs.push(Heir {
            name: "Heirs".into(),
            share: 1.0,
            lineal: true,
        });
    }
    let total_share: f64 = heirs.iter().map(|h| h.share).sum();
    let weights: Vec<u64> = heirs
        .iter()
        .map(|h| ((h.share / total_share) * 1e12).round() as u64)
        .collect();
    let inherited_total = Money::from_cents(pots.left.iter().sum());
    let inherited = inherited_total.allocate(&weights);
    let inheritance: Vec<Money> = heirs
        .iter()
        .zip(&inherited)
        .map(|(h, &amt)| inheritance_tax(&input.state, amt, h.lineal))
        .collect();
    let inheritance_total = pots.take_even("inheritanceTax", inheritance.iter().copied().sum());
    // Pre-tax money reaching heirs is income to them over the next ten years.
    let deferred_left = Money::from_cents(pots.left[DEFERRED]);
    let heir_income_tax = pots.take(
        "heirIncomeTax",
        deferred_left.mul_rate(input.heir_rate.clamp(0.0, 0.5)),
        &[DEFERRED],
    );
    let roth_to_heirs = Money::from_cents(pots.left[ROTH]);
    let deferred_to_heirs = Money::from_cents(pots.left[DEFERRED]);
    for i in 0..5 {
        let c = pots.left[i];
        if c > 0 {
            pots.add(i, "heirs", c);
        }
    }
    let heirs_total = Money::from_cents(pots.left.iter().sum());
    let income_parts = heir_income_tax.allocate(&weights);
    let ira_parts = (deferred_left).allocate(&weights);
    let heir_results: Vec<HeirResult> = heirs
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let net = inherited[i] - inheritance[i] - income_parts[i];
            HeirResult {
                name: h.name.clone(),
                share_bp: ((h.share / total_share) * 10_000.0).round() as i64,
                inherited_cents: inherited[i].cents(),
                inheritance_tax_cents: inheritance[i].cents(),
                income_tax_cents: income_parts[i].cents(),
                net_cents: net.cents(),
                ira_per_year_cents: ira_parts[i].cents() / crate::estate::INHERITED_IRA_YEARS,
            }
        })
        .collect();
    // Rounding in the shares must not leave a cent unaccounted for.
    let mut heir_results = heir_results;
    let sum_net: i64 = heir_results.iter().map(|h| h.net_cents).sum();
    if let Some(first) = heir_results.first_mut() {
        first.net_cents += heirs_total.cents() - sum_net;
    }

    let drag = selling
        + debts
        + final_return
        + admin
        + state_tax
        + federal
        + inheritance_total
        + heir_income_tax;
    let intended = gross - charity;
    if state_rules(&input.state).is_some() {
        notes.push(format!(
            "{} estate tax brackets are smoothed, and its exemption is held in today's dollars.",
            input.state.trim().to_ascii_uppercase()
        ));
    }
    if cliff {
        notes.push("New York's cliff applies: an estate more than 5% over the exemption is taxed from the first dollar.".into());
    }
    if has_inheritance_tax(&input.state) {
        notes.push("Inheritance tax uses each state's rate for children and grandchildren, and a middle rate for other heirs.".into());
    }
    if deferred_to_heirs > Money::ZERO {
        notes.push("A surviving spouse, a minor child or a disabled heir can stretch an inherited IRA past ten years; the report assumes the ten-year rule.".into());
    }
    let mut links = pots.links;
    links.retain(|l| l.cents > 0);
    EstateReport {
        year: input.year,
        state: input.state.trim().to_ascii_uppercase(),
        gross_cents: gross.cents(),
        assets: assets.iter().map(|m| m.cents()).collect(),
        debts_cents: debts.cents(),
        final_return_cents: final_return.cents(),
        admin_cents: admin.cents(),
        selling_cents: selling.cents(),
        charity_cents: charity.cents(),
        charity_from_deferred_cents: charity_from_deferred.cents(),
        giving_tax_saved_cents: charity_from_deferred
            .mul_rate(input.heir_rate.clamp(0.0, 0.5))
            .cents(),
        federal_exemption_cents: exemption.cents(),
        federal_tax_cents: federal.cents(),
        state_tax_cents: state_tax.cents(),
        state_cliff: cliff,
        inheritance_tax_cents: inheritance_total.cents(),
        heir_income_tax_cents: heir_income_tax.cents(),
        drag_cents: drag.cents(),
        heirs_cents: heirs_total.cents(),
        net_legacy_cents: (heirs_total + charity).cents(),
        heirs_share_of_intended: if intended > Money::ZERO {
            heirs_total.cents() as f64 / intended.cents() as f64
        } else {
            0.0
        },
        step_up_gain_cents: assets[TAXABLE]
            .mul_rate(a.taxable_gain_share.clamp(0.0, 1.0))
            .cents(),
        roth_to_heirs_cents: roth_to_heirs.cents(),
        heirs: heir_results,
        links,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(trad: i64, taxable: i64, roth: i64, real: i64, cash: i64) -> EstateInput {
        EstateInput {
            year: 2060,
            filing: FilingStatus::Single,
            state: "TX".into(),
            accounts: Accounts {
                cash: Money::from_dollars(cash),
                taxable: Money::from_dollars(taxable),
                taxable_gain_share: 0.4,
                traditional: Money::from_dollars(trad),
                roth: Money::from_dollars(roth),
            },
            real_assets: Money::from_dollars(real),
            debts: Money::ZERO,
            final_income_tax: Money::ZERO,
            charity_share: 0.0,
            heirs: vec![
                Heir {
                    name: "Nora".into(),
                    share: 1.0,
                    lineal: true,
                },
                Heir {
                    name: "Leo".into(),
                    share: 1.0,
                    lineal: true,
                },
            ],
            heir_rate: 0.24,
            admin_rate: 0.0,
            selling_rate: 0.0,
        }
    }

    fn link(r: &EstateReport, from: &str, to: &str) -> i64 {
        r.links
            .iter()
            .filter(|l| l.from == from && l.to == to)
            .map(|l| l.cents)
            .sum()
    }

    /// Every dollar of the gross estate ends up somewhere.
    fn balanced(r: &EstateReport) {
        let out: i64 = r.links.iter().map(|l| l.cents).sum();
        assert_eq!(out, r.gross_cents, "links add up to the estate");
        assert_eq!(r.drag_cents + r.net_legacy_cents, r.gross_cents);
        let heirs: i64 = r.heirs.iter().map(|h| h.net_cents).sum();
        assert_eq!(heirs, r.heirs_cents);
        for (i, k) in ASSETS.iter().enumerate() {
            let from: i64 = r
                .links
                .iter()
                .filter(|l| l.from == *k)
                .map(|l| l.cents)
                .sum();
            assert_eq!(from, r.assets[i], "{k} is fully used");
        }
    }

    #[test]
    fn a_plain_estate_pays_only_income_tax_on_pre_tax_money() {
        let r = settle(&input(1_000_000, 500_000, 200_000, 0, 50_000));
        balanced(&r);
        assert_eq!(r.federal_tax_cents, 0);
        assert_eq!(r.state_tax_cents, 0);
        assert_eq!(
            r.heir_income_tax_cents,
            Money::from_dollars(240_000).cents()
        );
        assert_eq!(r.heirs_cents, Money::from_dollars(1_510_000).cents());
        assert_eq!(r.heirs[0].net_cents, r.heirs[1].net_cents);
        assert_eq!(
            r.heirs[0].ira_per_year_cents,
            Money::from_dollars(50_000).cents()
        );
        // Roth and stepped-up taxable money reach heirs whole.
        assert_eq!(r.roth_to_heirs_cents, Money::from_dollars(200_000).cents());
        assert_eq!(r.step_up_gain_cents, Money::from_dollars(200_000).cents());
        assert_eq!(
            link(&r, "taxable", "heirs"),
            Money::from_dollars(500_000).cents()
        );
    }

    #[test]
    fn charity_takes_pre_tax_money_first_and_saves_income_tax() {
        let mut i = input(1_000_000, 1_000_000, 0, 0, 0);
        i.charity_share = 0.2;
        let r = settle(&i);
        balanced(&r);
        assert_eq!(r.charity_cents, Money::from_dollars(400_000).cents());
        assert_eq!(r.charity_from_deferred_cents, r.charity_cents);
        assert_eq!(
            r.giving_tax_saved_cents,
            Money::from_dollars(96_000).cents()
        );
        assert_eq!(
            r.heir_income_tax_cents,
            Money::from_dollars(144_000).cents()
        );
        // Heirs were meant to get 1.6M and keep 1.456M.
        assert!((r.heirs_share_of_intended - 0.91).abs() < 1e-9);
    }

    #[test]
    fn bills_come_from_cash_then_taxable_and_selling_from_real_assets() {
        let mut i = input(0, 100_000, 0, 500_000, 20_000);
        i.debts = Money::from_dollars(50_000);
        i.final_income_tax = Money::from_dollars(5_000);
        i.selling_rate = 0.06;
        i.admin_rate = 0.02;
        let r = settle(&i);
        balanced(&r);
        assert_eq!(r.selling_cents, Money::from_dollars(30_000).cents());
        assert_eq!(link(&r, "real", "selling"), r.selling_cents);
        assert_eq!(
            link(&r, "cash", "debts"),
            Money::from_dollars(20_000).cents()
        );
        assert_eq!(
            link(&r, "taxable", "debts"),
            Money::from_dollars(30_000).cents()
        );
        // Admin is 2% of what passes through the will (taxable, real, cash = 620k).
        assert_eq!(r.admin_cents, Money::from_dollars(12_400).cents());
    }

    #[test]
    fn federal_tax_is_forty_percent_over_the_exemption_after_deductions() {
        let mut i = input(0, 20_000_000, 0, 0, 0);
        i.charity_share = 0.1;
        let r = settle(&i);
        balanced(&r);
        // 20M less 2M to charity = 18M, 3M over the 15M exemption.
        assert_eq!(r.federal_tax_cents, Money::from_dollars(1_200_000).cents());
        let mut couple = input(0, 20_000_000, 0, 0, 0);
        couple.filing = FilingStatus::MarriedJoint;
        assert_eq!(settle(&couple).federal_tax_cents, 0);
    }

    #[test]
    fn state_estate_tax_is_deducted_before_the_federal_tax() {
        let mut i = input(0, 20_000_000, 0, 0, 0);
        i.state = "wa".into();
        let r = settle(&i);
        balanced(&r);
        assert!(r.state_tax_cents > 0);
        let fed = (Money::from_dollars(20_000_000)
            - Money::from_cents(r.state_tax_cents)
            - Money::from_dollars(15_000_000))
        .mul_rate(0.4);
        assert_eq!(r.federal_tax_cents, fed.cents());
        assert!(r.notes.iter().any(|n| n.contains("WA")));
    }

    #[test]
    fn state_tables_climb_to_their_top_rate() {
        // Below the exemption: nothing.
        assert_eq!(
            state_estate_tax("MA", Money::from_dollars(1_900_000)).0,
            Money::ZERO
        );
        // Vermont is flat 16% over $5M.
        assert_eq!(
            state_estate_tax("VT", Money::from_dollars(6_000_000)).0,
            Money::from_dollars(160_000)
        );
        // Washington: 10% at the start, 20% at the top, so between 10% and 20% on average.
        let (wa, _) = state_estate_tax("WA", Money::from_dollars(9_000_000));
        assert!(wa > Money::from_dollars(600_000) && wa < Money::from_dollars(1_200_000));
        assert_eq!(wa, Money::from_dollars(900_000));
        // Over the top: the top rate on the rest.
        let (wa2, _) = state_estate_tax("WA", Money::from_dollars(10_000_000));
        assert_eq!(wa2 - wa, Money::from_dollars(200_000));
        // Not an estate tax state.
        assert_eq!(
            state_estate_tax("FL", Money::from_dollars(50_000_000)).0,
            Money::ZERO
        );
        // Connecticut caps the tax at $15M.
        assert_eq!(
            state_estate_tax("CT", Money::from_dollars(500_000_000)).0,
            Money::from_dollars(15_000_000)
        );
    }

    #[test]
    fn new_york_cliff_taxes_the_whole_estate() {
        let (just_over, c1) = state_estate_tax("NY", Money::from_dollars(7_500_000));
        assert!(!c1);
        let (cliff, c2) = state_estate_tax("NY", Money::from_dollars(7_800_000));
        assert!(c2);
        assert!(
            cliff.cents() > just_over.cents() * 10,
            "{cliff} vs {just_over}"
        );
    }

    #[test]
    fn inheritance_tax_follows_the_heir() {
        let m = Money::from_dollars(1_000_000);
        assert_eq!(inheritance_tax("PA", m, true), Money::from_dollars(45_000));
        assert_eq!(inheritance_tax("NE", m, true), Money::from_dollars(9_000));
        assert_eq!(inheritance_tax("NJ", m, true), Money::ZERO);
        assert_eq!(
            inheritance_tax("NJ", m, false),
            Money::from_dollars(150_000)
        );
        assert_eq!(inheritance_tax("TX", m, false), Money::ZERO);
        let mut i = input(0, 2_000_000, 0, 0, 0);
        i.state = "PA".into();
        let r = settle(&i);
        balanced(&r);
        assert_eq!(r.inheritance_tax_cents, Money::from_dollars(90_000).cents());
        assert_eq!(
            r.heirs[0].inheritance_tax_cents,
            Money::from_dollars(45_000).cents()
        );
    }

    #[test]
    fn uneven_shares_and_no_heirs() {
        let mut i = input(0, 900_000, 0, 0, 0);
        i.heirs[0].share = 2.0;
        let r = settle(&i);
        balanced(&r);
        assert_eq!(r.heirs[0].net_cents, Money::from_dollars(600_000).cents());
        assert_eq!(r.heirs[0].share_bp, 6667);
        i.heirs.clear();
        let r = settle(&i);
        balanced(&r);
        assert_eq!(r.heirs.len(), 1);
        assert_eq!(r.heirs[0].name, "Heirs");
    }

    #[test]
    fn an_empty_or_underwater_estate_stays_balanced() {
        let r = settle(&input(0, 0, 0, 0, 0));
        balanced(&r);
        assert_eq!(r.heirs_share_of_intended, 0.0);
        let mut i = input(0, 0, 0, 0, 10_000);
        i.debts = Money::from_dollars(50_000);
        let r = settle(&i);
        balanced(&r);
        assert_eq!(r.debts_cents, Money::from_dollars(10_000).cents());
        assert!(!r.notes.is_empty());
    }
}
