use fin_app::add_accounts::{amortized_payment, NewDebt};
use fin_app::model::Completer;
use fin_app::App;
use fin_core::NaiveDate;
use std::sync::Arc;

fn app() -> App {
    App::in_memory()
        .unwrap()
        .with_clock(|| NaiveDate::from_ymd_opt(2026, 12, 16).unwrap())
}

fn debt(name: &str, kind: &str, owed: i64, apr: i64, pay: i64, term: Option<i64>) -> NewDebt {
    NewDebt {
        name: name.into(),
        kind: kind.into(),
        owed_cents: owed,
        apr_bp: apr,
        payment_cents: pay,
        term_months: term,
    }
}

#[test]
fn manual_accounts_count_on_net_worth() {
    let app = app();
    app.add_manual_account("Credit union savings", "Savings", 1_250_000)
        .unwrap();
    app.add_manual_account("Old 401k", "Retirement", 8_000_000)
        .unwrap();
    let sheet = app.balance_sheet().unwrap();
    assert_eq!(sheet.assets_cents, 9_250_000);
    assert_eq!(sheet.debts_cents, 0);
    assert!(app
        .add_manual_account("old 401K", "Savings", 1)
        .unwrap_err()
        .contains("already"));
    assert!(app
        .add_manual_account("Jar", "Piggy bank", 1)
        .unwrap_err()
        .contains("Choose one of"));
    assert!(app.add_manual_account("Jar", "Cash", -1).is_err());
    assert!(app.add_manual_account("  ", "Cash", 1).is_err());
}

#[test]
fn debts_show_on_net_worth_and_loans_with_terms() {
    let app = app();
    app.add_manual_account("Checking", "Checking", 5_000_000)
        .unwrap();
    app.add_debt(&debt(
        "Home mortgage",
        "Mortgage",
        30_000_000,
        650,
        210_000,
        Some(300),
    ))
    .unwrap();
    app.add_debt(&debt(
        "Loan from Mom",
        "family loan",
        500_000,
        0,
        0,
        Some(10),
    ))
    .unwrap();
    let sheet = app.balance_sheet().unwrap();
    assert_eq!(sheet.debts_cents, 30_500_000);
    assert_eq!(sheet.net_worth_cents, 5_000_000 - 30_500_000);
    let plan = app.debt_plan(0).unwrap();
    let mortgage = plan
        .debts
        .iter()
        .find(|d| d.name == "Home mortgage")
        .unwrap();
    assert_eq!(
        (mortgage.apr_bp, mortgage.min_cents, mortgage.term_months),
        (650, 210_000, Some(300))
    );
    // No payment typed: worked out from the term (0% over 10 months).
    let mom = plan
        .debts
        .iter()
        .find(|d| d.name == "Loan from Mom")
        .unwrap();
    assert_eq!(mom.min_cents, 50_000);
    assert!(plan.avalanche.is_some());
    // Changing the rate later keeps the term.
    app.set_debt_terms("Home mortgage", 600, 205_000).unwrap();
    let plan = app.debt_plan(0).unwrap();
    let mortgage = plan
        .debts
        .iter()
        .find(|d| d.name == "Home mortgage")
        .unwrap();
    assert_eq!(mortgage.term_months, Some(300));
}

#[test]
fn bad_debts_are_readable_errors() {
    let app = app();
    assert!(app
        .add_debt(&debt("Card", "Spaceship", 100, 0, 0, None))
        .unwrap_err()
        .contains("Choose one of"));
    assert!(app
        .add_debt(&debt("Card", "Credit card", 0, 0, 0, None))
        .is_err());
    assert!(app
        .add_debt(&debt("Card", "Credit card", 100, 20_000, 0, None))
        .is_err());
    assert!(app
        .add_debt(&debt("Card", "Credit card", 100, 0, -1, None))
        .is_err());
    assert!(app
        .add_debt(&debt("Card", "Credit card", 100, 0, 0, Some(0)))
        .is_err());
    assert!(app.balance_sheet().unwrap().debts.is_empty());
}

#[test]
fn amortized_payment_matches_the_usual_formula() {
    // $200,000 at 6% over 30 years is about $1,199.10 a month.
    assert_eq!(amortized_payment(20_000_000, 600, 360), Some(119_911));
    assert_eq!(amortized_payment(120_000, 0, 12), Some(10_000));
    assert_eq!(amortized_payment(0, 600, 12), None);
    assert_eq!(amortized_payment(100, 600, 0), None);
}

struct Fixed(&'static str);
impl Completer for Fixed {
    fn complete(&self, _: &str) -> Result<String, String> {
        Ok(self.0.into())
    }
}

#[test]
fn ai_estimate_comes_back_as_a_range() {
    let mut app = app();
    assert!(app
        .estimate_value("Vehicle", "2019 Honda Civic EX")
        .is_err());
    app.set_embedded_model(Some(Arc::new(Fixed(
        r#"{"low":15000,"likely":17500,"high":20000,"basis":"Typical used prices for that model."}"#,
    ))));
    let e = app
        .estimate_value("vehicle", "2019 Honda Civic EX, 60000 miles")
        .unwrap();
    assert_eq!(e.likely_cents, 1_750_000);
    assert!(app.estimate_value("Spaceship", "a big one").is_err());
    assert!(app.estimate_value("Vehicle", "car").is_err());
    // Nothing was added.
    assert!(app.balance_sheet().unwrap().assets.is_empty());
}

#[test]
fn bad_ai_estimate_is_a_readable_error() {
    let mut app = app();
    app.set_embedded_model(Some(Arc::new(Fixed("I can't say"))));
    assert!(app
        .estimate_value("Property", "3 bed house in Spokane")
        .unwrap_err()
        .contains("usable estimate"));
}

#[test]
fn net_worth_shows_the_label_each_was_added_with() {
    let app = app();
    app.add_manual_account("Kids 529", "529 college savings", 100)
        .unwrap();
    app.add_debt(&debt(
        "Hospital bill",
        "medical debt",
        40_000,
        0,
        5_000,
        None,
    ))
    .unwrap();
    let sheet = app.balance_sheet().unwrap();
    assert_eq!(sheet.assets[0].kind, "529 college savings");
    assert_eq!(sheet.debts[0].kind, "Medical debt");
}
