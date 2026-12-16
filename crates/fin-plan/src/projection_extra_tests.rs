//! Glide path, tax-law what-if and paying planned costs from a chosen account.
use super::fixtures::couple;
use super::*;
use crate::glide::{Glide, GlidePath};
use crate::taxlaw;

fn row(p: &Projection, year: i32) -> &YearRow {
    p.rows.iter().find(|r| r.year == year).unwrap()
}

#[test]
fn a_glide_path_earns_more_while_young_and_less_later() {
    let flat = project_constant(&couple(), 0.04);
    let mut g = couple();
    g.extra.glide = Some(Glide::new(GlidePath::standard(65)));
    let glided = project_constant(&g, 0.04);
    // Working years at 90% stocks grow faster than 60/40.
    assert!(row(&glided, 2035).end_balance > row(&flat, 2035).end_balance);
    // A 60/40 glide is the same plan.
    let mut same = couple();
    same.extra.glide = Some(Glide::new(GlidePath {
        start_stock: 0.6,
        end_stock: 0.6,
        start_age: 40,
        end_age: 70,
    }));
    assert_eq!(
        project_constant(&same, 0.04).final_balance(),
        flat.final_balance()
    );
}

#[test]
fn monte_carlo_follows_the_glide_path() {
    use crate::montecarlo::{run, ReturnModel};
    let m = ReturnModel {
        mean: 0.04,
        stdev: 0.11,
    };
    let mut g = couple();
    g.extra.glide = Some(Glide::new(GlidePath {
        start_stock: 1.0,
        end_stock: 1.0,
        start_age: 0,
        end_age: 0,
    }));
    let all_stocks = run(&g, m, 300, 7);
    let base = run(&couple(), m, 300, 7);
    // All stocks spreads outcomes wider than 60/40.
    let spread = |r: &crate::montecarlo::MonteCarloResult| r.p90.cents() - r.p10.cents();
    assert!(spread(&all_stocks) > spread(&base));
}

#[test]
fn resolving_assumptions_sets_the_glide_reference() {
    use crate::params::{Assumptions, Picks};
    let mut g = couple();
    g.extra.glide = Some(Glide::new(GlidePath::standard(65)));
    let mut picks = Picks::new();
    picks.insert("real_return".into(), "Cautious".into());
    let (plan, _) = crate::scenario::resolve(&g, &Assumptions::defaults(), &picks).unwrap();
    let glide = plan.extra.glide.unwrap();
    assert_eq!(glide.ref_return, 0.02);
    assert_eq!(glide.ref_volatility, 0.11);
}

#[test]
fn a_tax_rise_costs_more_only_from_its_year() {
    let base = project_constant(&couple(), 0.04);
    let mut c = couple();
    c.extra.tax_law = taxlaw::preset("higher");
    let changed = project_constant(&c, 0.04);
    assert_eq!(row(&changed, 2029).taxes, row(&base, 2029).taxes);
    assert!(row(&changed, 2030).income_tax > row(&base, 2030).income_tax);
    assert!(changed.final_balance() < base.final_balance());
    let total = |p: &Projection| p.rows.iter().map(|r| r.taxes).sum::<Money>();
    assert!(total(&changed) > total(&base));
}

fn with_roof(pot: Option<Pot>) -> PlanInput {
    let mut c = couple();
    c.one_time_costs.push(OneTimeCost {
        year: 2045,
        amount: Money::from_dollars(40_000),
    });
    if let Some(pot) = pot {
        c.extra.paid_from.push(PaidFrom {
            year: 2045,
            amount: Money::from_dollars(40_000),
            pot,
        });
    }
    c
}

#[test]
fn a_cost_paid_from_roth_adds_no_tax() {
    let usual = project_constant(&with_roof(None), 0.04);
    let roth = project_constant(&with_roof(Some(Pot::Roth)), 0.04);
    // Retired in 2045 (age 69): the usual order draws taxable money first; paying from Roth
    // takes no gains, so the year's income on the return is lower or equal.
    assert!(row(&roth, 2045).agi <= row(&usual, 2045).agi);
    assert!(roth.rows.iter().all(|r| r.end_balance >= Money::ZERO));
}

#[test]
fn a_cost_paid_from_pre_tax_money_is_taxed() {
    let usual = project_constant(&with_roof(None), 0.04);
    let pretax = project_constant(&with_roof(Some(Pot::Traditional)), 0.04);
    let (u, t) = (row(&usual, 2045), row(&pretax, 2045));
    assert!(t.agi >= u.agi + Money::from_dollars(30_000));
    assert!(t.income_tax > u.income_tax);
}

#[test]
fn a_cost_paid_from_an_account_during_working_years_still_comes_from_it() {
    // In 2030 pay covers spending; the chosen account still pays, and what wasn't needed is
    // saved, so the total barely moves while pre-tax money shrinks.
    let mut c = couple();
    c.one_time_costs.push(OneTimeCost {
        year: 2030,
        amount: Money::from_dollars(10_000),
    });
    let usual = project_constant(&c, 0.0);
    c.extra.paid_from.push(PaidFrom {
        year: 2030,
        amount: Money::from_dollars(10_000),
        pot: Pot::Cash,
    });
    let cash = project_constant(&c, 0.0);
    assert_eq!(row(&cash, 2030).withdrawals, Money::from_dollars(10_000));
    assert_eq!(row(&cash, 2030).end_balance, row(&usual, 2030).end_balance);
}

#[test]
fn an_empty_account_falls_back_to_the_usual_order() {
    let mut c = with_roof(Some(Pot::Cash));
    c.accounts.cash = Money::ZERO;
    let p = project_constant(&c, 0.04);
    let usual = project_constant(&with_roof(None), 0.04);
    assert!(p.succeeded());
    assert!(row(&p, 2045).withdrawals >= row(&usual, 2045).withdrawals - Money::from_dollars(1));
}
