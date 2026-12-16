//! Student loans in the plan: payments as costs, taxable forgiveness, the comparison of plans,
//! and loans found on the balance sheet.
use fin_app::add_accounts::NewDebt;
use fin_app::household::Household;
use fin_app::student_loans::StudentLoanRow;
use fin_app::App;
use fin_core::NaiveDate;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 16).unwrap()
}

fn loan(balance: i64, plan: &str) -> StudentLoanRow {
    StudentLoanRow {
        name: "Federal loans".into(),
        balance_cents: balance * 100,
        plan: plan.into(),
        ..Default::default()
    }
}

fn cost_in(p: &fin_plan::projection::PlanInput, year: i32) -> i64 {
    p.one_time_costs
        .iter()
        .filter(|c| c.year == year)
        .map(|c| c.amount.cents())
        .sum()
}

#[test]
fn standard_payments_are_costs_for_ten_years() {
    let mut h = Household::sample();
    h.student_loans = vec![loan(30_000, "standard")];
    let p = h.plan_input(today()).unwrap();
    // About $341 a month at the default 6.52% rate.
    assert!(
        (cost_in(&p, 2026) - 341 * 1200).abs() < 2_000,
        "{}",
        cost_in(&p, 2026)
    );
    assert!(cost_in(&p, 2035) > 0);
    assert_eq!(cost_in(&p, 2036), 0);
}

#[test]
fn a_payment_already_in_spending_counts_only_when_it_ends() {
    let mut h = Household::sample();
    let mut l = loan(30_000, "standard");
    l.in_spending = true;
    l.payment_cents = Some(34_100);
    h.student_loans = vec![l];
    let p = h.plan_input(today()).unwrap();
    assert!(cost_in(&p, 2027).abs() < 1_000);
    // Once paid off, spending falls by the payment.
    assert_eq!(cost_in(&p, 2040), -34_100 * 12);
}

#[test]
fn income_driven_forgiveness_is_taxed_as_income_but_brings_no_cash() {
    let mut h = Household::sample();
    let mut l = loan(250_000, "ibr");
    l.idr_done = 230;
    h.student_loans = vec![l];
    let p = h.plan_input(today()).unwrap();
    let taxed: Vec<_> = p
        .streams
        .iter()
        .filter(|s| s.label.contains("forgiven"))
        .collect();
    assert_eq!(taxed.len(), 1);
    let t = taxed[0];
    assert_eq!(t.start_year, 2026);
    assert!(t.payroll_exempt);
    // The same amount comes back out as a cost, on top of that year's payments.
    assert!(cost_in(&p, 2026) >= t.annual_gross.cents());
}

#[test]
fn pslf_forgiveness_is_not_taxed() {
    let mut h = Household::sample();
    let mut l = loan(150_000, "ibr");
    l.pslf = true;
    l.pslf_done = 100;
    h.student_loans = vec![l];
    let p = h.plan_input(today()).unwrap();
    assert!(!p.streams.iter().any(|s| s.label.contains("forgiven")));
    assert_eq!(cost_in(&p, 2028), 0);
}

#[test]
fn bad_loans_are_refused_in_plain_words() {
    let mut h = Household::sample();
    h.student_loans = vec![loan(10_000, "save")];
    assert!(h
        .plan_input(today())
        .unwrap_err()
        .contains("repayment plan"));
    h.student_loans = vec![StudentLoanRow {
        rate_bp: Some(5_000),
        ..loan(10_000, "rap")
    }];
    assert!(h.plan_input(today()).unwrap_err().contains("0% to 30%"));
    h.student_loans = vec![StudentLoanRow {
        person: 3,
        ..loan(10_000, "rap")
    }];
    assert!(h.plan_input(today()).unwrap_err().contains("whose loan"));
}

#[test]
fn the_view_compares_every_plan_and_the_balance_sheet_offers_loans() {
    let a = App::in_memory().unwrap().with_clock(today);
    a.add_debt(&NewDebt {
        name: "Navient".into(),
        kind: "Student loan".into(),
        owed_cents: 4_200_000,
        apr_bp: 550,
        payment_cents: 0,
        term_months: Some(96),
    })
    .unwrap();
    let c = a.student_loan_candidates().unwrap();
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].balance_cents, 4_200_000);
    assert_eq!(c[0].rate_bp, Some(550));

    let mut h = Household::sample();
    h.student_loans = vec![StudentLoanRow {
        account: Some("Navient".into()),
        rate_bp: Some(550),
        ..loan(42_000, "standard")
    }];
    a.save_household(&h).unwrap();
    assert!(a.student_loan_candidates().unwrap().is_empty());
    let v = a.student_loans_view().unwrap();
    assert_eq!(v.len(), 1);
    assert!(v[0].id.len() == 12);
    let plans: Vec<_> = v[0].compare.iter().map(|o| o.plan.as_str()).collect();
    assert!(plans.contains(&"rap") && plans.contains(&"ibr") && !plans.contains(&"private"));
    let std = v[0].compare.iter().find(|o| o.plan == "standard").unwrap();
    assert_eq!(std.paid_off_year, Some(2035));
    assert!(v[0]
        .compare
        .iter()
        .all(|o| o.cost_cents >= o.total_paid_cents));
}
