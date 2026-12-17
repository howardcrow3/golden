use fin_app::add_accounts::NewDebt;
use fin_app::goals::{Goal, GoalLink};
use fin_app::paydown::{amortized, debt_group, PayDownSettings};
use fin_app::App;
use fin_core::NaiveDate;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 17).unwrap()
}

fn app() -> App {
    App::in_memory().unwrap().with_clock(today)
}

fn debt(a: &App, name: &str, kind: &str, owed: i64, apr: i64, pay: i64) -> i64 {
    a.add_debt(&NewDebt {
        name: name.into(),
        kind: kind.into(),
        owed_cents: owed,
        apr_bp: apr,
        payment_cents: pay,
        term_months: None,
    })
    .unwrap()
}

#[test]
fn with_no_debts_examples_show_how_it_works() {
    let p = app().pay_down(None, None).unwrap();
    assert!(p.example);
    assert_eq!(p.debts.len(), 3);
    assert!(p
        .debts
        .iter()
        .all(|d| d.assumed && d.name.starts_with("Example")));
    assert_eq!(p.ways.len(), 3);
    assert!(p.ways.iter().all(|w| w.feasible && w.debt_free.is_some()));
    assert_eq!(p.timeline[0].month, "2026-12");
    assert_eq!(p.timeline.last().unwrap().balances, vec![0, 0, 0]);
}

#[test]
fn every_debt_is_listed_without_setting_anything_up() {
    let mut a = app();
    debt(&a, "Visa", "Credit card", 300_000, 2_199, 9_000);
    debt(&a, "Home", "Mortgage", 30_000_000, 625, 0);
    a.import_statement(
        "Date,Description,Amount\n12/01/2026,STORE,-500.00\n".as_bytes(),
        "Chase Freedom",
        "credit",
    )
    .unwrap();
    let p = a.pay_down(None, None).unwrap();
    assert!(!p.example);
    let by = |n: &str| p.debts.iter().find(|d| d.name == n).unwrap();
    assert_eq!(by("Visa").group, "Credit card");
    assert!(!by("Visa").assumed);
    assert_eq!(by("Visa").payment_cents, 9_000);
    assert_eq!(by("Home").group, "Mortgage");
    // An imported card with no terms gets a typical rate and 3% (at least $25), marked.
    let chase = by("Chase Freedom");
    assert!(chase.assumed);
    assert_eq!((chase.apr_bp, chase.payment_cents), (2_200, 2_500));
    assert_eq!(p.principal_cents, 300_000 + 30_000_000 + 50_000);
    assert!(p.debts.iter().all(|d| d.paid_off.is_some()));
}

#[test]
fn avalanche_saves_interest_and_extra_money_saves_more() {
    let a = app();
    debt(&a, "Card", "Credit card", 500_000, 2_499, 15_000);
    debt(&a, "Car", "Auto loan", 1_200_000, 500, 30_000);
    let p = a.pay_down(None, Some(20_000)).unwrap();
    let way = |m: &str| p.ways.iter().find(|w| w.mode == m).unwrap().clone();
    assert!(way("avalanche").interest_cents <= way("snowball").interest_cents);
    assert!(way("avalanche").interest_cents < way("planned").interest_cents);
    let none = a.pay_down(Some("avalanche".into()), Some(0)).unwrap();
    assert!(
        none.ways[1].interest_cents > way("avalanche").interest_cents,
        "paying $200 more a month costs less interest"
    );
    assert_eq!(p.mode, "planned");
    assert_eq!(none.mode, "avalanche");
}

#[test]
fn settings_leave_debts_out_and_remember_the_way() {
    let a = app();
    let card = debt(&a, "Card", "Credit card", 100_000, 1_999, 5_000);
    debt(&a, "Car", "Auto loan", 900_000, 600, 25_000);
    a.set_pay_down_settings(PayDownSettings {
        excluded: vec![card],
        mode: "snowball".into(),
        extra_cents: 1_000,
    })
    .unwrap();
    let p = a.pay_down(None, None).unwrap();
    assert_eq!(p.mode, "snowball");
    assert_eq!(p.extra_cents, 1_000);
    assert_eq!(p.included, ["Car"]);
    assert_eq!(p.principal_cents, 900_000);
    let c = p.debts.iter().find(|d| d.name == "Card").unwrap();
    assert!(c.excluded && c.paid_off.is_none());
    assert!(a
        .set_pay_down_settings(PayDownSettings {
            extra_cents: -1,
            ..Default::default()
        })
        .is_err());
}

#[test]
fn a_pay_down_goal_names_the_debt_and_can_pay_more() {
    let a = app();
    let card = debt(&a, "Card", "Credit card", 100_000, 1_999, 5_000);
    a.set_goal(Goal {
        name: "Card free".into(),
        kind: "pay_down".into(),
        links: vec![GoalLink {
            account_id: card,
            cents: None,
        }],
        monthly_cents: Some(20_000),
        image: "card".into(),
        ..Default::default()
    })
    .unwrap();
    let d = &a.pay_down(None, None).unwrap().debts[0];
    assert_eq!(d.goal.as_deref(), Some("Card free"));
    assert_eq!(d.payment_cents, 20_000);
    assert_eq!(d.image, "card");
}

#[test]
fn groups_and_payments() {
    assert_eq!(debt_group("HELOC", "Home equity", "loan"), "Line of credit");
    assert_eq!(debt_group("", "Sallie Mae student", "loan"), "Student loan");
    assert_eq!(debt_group("", "Amex", "loan"), "Credit card");
    assert_eq!(debt_group("", "Personal", "loan"), "Loan");
    assert_eq!(amortized(120_000, 0, 12), 10_000);
    // $200,000 at 6% over 30 years is $1,199.10 a month.
    assert_eq!(amortized(20_000_000, 600, 360), 119_911);
}

#[test]
fn start_is_the_most_owed_so_paid_share_can_show() {
    let mut a = app();
    a.import_statement(
        "Date,Description,Amount\n11/01/2026,STORE,-800.00\n11/20/2026,PAYMENT,300.00\n12/01/2026,CAFE,-50.00\n"
            .as_bytes(),
        "Chase Freedom",
        "credit",
    )
    .unwrap();
    let p = a.pay_down(None, None).unwrap();
    let d = p.debts.iter().find(|d| d.name == "Chase Freedom").unwrap();
    assert_eq!(d.balance_cents, 55_000);
    assert_eq!(d.start_cents, 80_000);
    // Examples carry a start too, above what is owed now.
    let e = app().pay_down(None, None).unwrap();
    assert!(e.debts.iter().all(|d| d.start_cents > d.balance_cents));
}
