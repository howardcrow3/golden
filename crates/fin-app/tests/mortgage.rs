use fin_app::mortgage::{summarize, MortgageDetails, NewMortgage};
use fin_app::App;
use fin_core::NaiveDate;
use fin_plan::mortgage::Arm;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 16).unwrap()
}

fn app() -> App {
    App::in_memory().unwrap().with_clock(today)
}

/// $300,000 at 6.5% over 30 years, first payment January 2022: 60 payments made by Dec 2026.
fn started() -> MortgageDetails {
    MortgageDetails {
        original_cents: Some(30_000_000),
        first_payment: Some("2022-01".into()),
        term_months: Some(360),
        apr_bp: Some(650),
        property_tax_cents: 40_000,
        insurance_cents: 15_000,
        escrowed: true,
        ..Default::default()
    }
}

#[test]
fn start_amount_and_term_give_payment_balance_and_months_left() {
    let s = summarize(&started(), None, None, today());
    assert!(s.complete);
    assert_eq!(s.payments_made, 60);
    assert_eq!(s.months_left, 300);
    assert_eq!(s.payment_cents, 189_621);
    assert!(
        (s.balance_cents - 28_083_300).abs() < 1_000,
        "{}",
        s.balance_cents
    );
    assert_eq!(s.escrow_cents, 55_000);
    assert_eq!(s.total_payment_cents, 189_621 + 55_000);
    assert_eq!(s.payoff_month.as_deref(), Some("2051-12"));
    assert!(s.worked_out.contains(&"payment".to_string()));
    assert!(s.worked_out.contains(&"balance".to_string()));
}

#[test]
fn three_of_four_numbers_give_the_fourth() {
    let d = MortgageDetails {
        apr_bp: Some(650),
        months_left: Some(360),
        ..Default::default()
    };
    let s = summarize(&d, Some(30_000_000), None, today());
    assert_eq!(s.payment_cents, 189_621);
    assert_eq!(s.worked_out, vec!["payment".to_string()]);

    let d = MortgageDetails {
        payment_cents: Some(189_621),
        months_left: Some(360),
        ..Default::default()
    };
    let s = summarize(&d, Some(30_000_000), None, today());
    assert_eq!(s.apr_bp, 650);
    assert_eq!(s.worked_out, vec!["rate".to_string()]);
}

#[test]
fn too_little_is_incomplete_not_an_error() {
    let s = summarize(&MortgageDetails::default(), Some(1_000_000), None, today());
    assert!(!s.complete);
}

#[test]
fn a_balance_far_from_the_schedule_gets_a_note() {
    let s = summarize(&started(), Some(25_000_000), None, today());
    assert!(
        s.notes.iter().any(|n| n.contains("Extra payments")),
        "{:?}",
        s.notes
    );
    let s = summarize(&started(), Some(28_100_000), None, today());
    assert!(s.notes.is_empty(), "{:?}", s.notes);
}

#[test]
fn home_value_gives_equity_and_loan_to_value() {
    let s = summarize(&started(), Some(28_000_000), Some(40_000_000), today());
    assert_eq!(s.equity_cents, Some(12_000_000));
    assert_eq!(s.ltv_bp, Some(7_000));
}

#[test]
fn pmi_drops_at_78_percent_of_price() {
    let mut d = started();
    d.pmi_cents = 12_500;
    d.home_price_cents = Some(33_000_000);
    let s = summarize(&d, None, None, today());
    assert_eq!(s.pmi_cents, 12_500);
    let ends = s.pmi_ends.clone().unwrap();
    assert!(
        ends.as_str() > "2027-01" && ends.as_str() < "2036-01",
        "{ends}"
    );
    // Without a price or date it keeps running and says what's missing.
    d.home_price_cents = None;
    let s = summarize(&d, None, None, today());
    assert!(s
        .notes
        .iter()
        .any(|n| n.contains("PMI") || n.contains("price")));
}

#[test]
fn extra_payment_saves_months_and_interest() {
    let mut d = started();
    d.extra_cents = 30_000;
    let s = summarize(&d, None, None, today());
    assert!(s.months_saved > 30, "{}", s.months_saved);
    assert!(s.interest_saved_cents > 5_000_000);
    assert_eq!(s.total_payment_cents, 189_621 + 55_000 + 30_000);
}

#[test]
fn adjustable_rate_shows_reset_and_worst_case() {
    let mut d = started();
    d.apr_bp = Some(500);
    d.arm = Some(Arm {
        fixed_months: 84,
        adjust_every_months: 6,
        expected_bp: 650,
        first_cap_bp: 200,
        periodic_cap_bp: 100,
        lifetime_cap_bp: 1_000,
    });
    let s = summarize(&d, None, None, today());
    assert_eq!(s.next_reset.as_deref(), Some("2029-01"));
    let after = s.payment_after_reset_cents.unwrap();
    assert!(after > s.payment_cents);
    assert!(s.worst_payment_cents.unwrap() > after);
}

#[test]
fn big_loans_prorate_the_deduction() {
    let d = MortgageDetails {
        apr_bp: Some(600),
        months_left: Some(360),
        first_payment: Some("2024-01".into()),
        ..Default::default()
    };
    let s = summarize(&d, Some(150_000_000), None, today());
    assert!(s.year_deductible_cents < s.year_interest_cents);
    assert!(
        (s.year_deductible_cents * 2 - s.year_interest_cents).abs() < s.year_interest_cents / 50
    );
}

#[test]
fn add_mortgage_creates_debt_home_and_loans_terms() {
    let app = app();
    let id = app
        .add_mortgage(&NewMortgage {
            name: "Home mortgage".into(),
            owed_cents: None,
            details: started(),
            new_home_cents: Some(42_000_000),
        })
        .unwrap();
    let sheet = app.balance_sheet().unwrap();
    assert!((sheet.debts_cents - 28_083_300).abs() < 1_000);
    assert_eq!(sheet.assets_cents, 42_000_000);
    let plan = app.debt_plan(0).unwrap();
    let row = &plan.debts[0];
    assert_eq!(row.apr_bp, 650);
    assert_eq!(row.min_cents, 189_621);
    assert_eq!(row.term_months, Some(300));
    let s = app.mortgage_summary(id).unwrap();
    assert!(s.home_value_cents == Some(42_000_000) && s.equity_cents.unwrap() > 13_000_000);
    assert_eq!(app.homes().unwrap().len(), 1);
}

#[test]
fn editing_saves_as_you_go_and_keeps_terms_in_step() {
    let app = app();
    let id = app
        .add_mortgage(&NewMortgage {
            name: "Home mortgage".into(),
            owed_cents: Some(28_000_000),
            details: started(),
            new_home_cents: None,
        })
        .unwrap();
    let mut d = app.mortgage_details(id).unwrap();
    d.extra_cents = 10_000;
    let s = app.set_mortgage(id, &d, Some(27_500_000)).unwrap();
    assert_eq!(s.balance_cents, 27_500_000);
    assert_eq!(
        app.debt_plan(0).unwrap().debts[0].min_cents,
        189_621 + 10_000
    );
    assert_eq!(app.mortgage_details(id).unwrap().extra_cents, 10_000);
    // Bad input is refused and nothing changes.
    d.apr_bp = Some(20_000);
    assert!(app.set_mortgage(id, &d, None).is_err());
    assert_eq!(app.mortgage_details(id).unwrap().apr_bp, Some(650));
    // Not a debt.
    assert!(app.set_mortgage(9_999, &started(), None).is_err());
}

#[test]
fn a_debt_added_the_short_way_starts_from_its_loans_terms() {
    let app = app();
    let id = app
        .add_debt(&fin_app::add_accounts::NewDebt {
            name: "Mortgage".into(),
            kind: "Mortgage".into(),
            owed_cents: 20_000_000,
            apr_bp: 400,
            payment_cents: 150_000,
            term_months: Some(200),
        })
        .unwrap();
    let d = app.mortgage_details(id).unwrap();
    assert_eq!(d.apr_bp, Some(400));
    assert_eq!(d.payment_cents, Some(150_000));
    assert!(d.escrowed);
    assert!(app.mortgage_summary(id).unwrap().complete);
}

#[test]
fn tax_year_adds_up_mortgages() {
    let app = app();
    let mut d = started();
    d.pmi_cents = 10_000;
    d.home_price_cents = Some(31_000_000);
    app.add_mortgage(&NewMortgage {
        name: "Home mortgage".into(),
        owed_cents: None,
        details: d,
        new_home_cents: None,
    })
    .unwrap();
    let t = app.mortgage_tax_year().unwrap();
    assert_eq!(t.mortgages, 1);
    assert!(
        t.interest_cents > 1_700_000 && t.interest_cents < 1_900_000,
        "{}",
        t.interest_cents
    );
    assert_eq!(t.deductible_interest_cents, t.interest_cents);
    assert_eq!(t.property_tax_cents, 480_000);
    assert_eq!(t.pmi_cents, 120_000);
}

const STATEMENT: &str = "Mortgage Statement
Statement Date: 12/01/2026
Loan Number: 0012345678
Property Address: 12 Example Lane, Springfield
Outstanding Principal $280,833.25
Interest Rate 6.500%
Maturity Date 12/01/2051
Original Loan Amount $300,000.00
Principal $375.03
Interest $1,521.18
Escrow (for Taxes and Insurance) $550.00
Regular Monthly Payment $2,446.21
Year to Date Taxes $4,800.00
Year to Date Insurance $1,800.00
";

#[test]
fn a_statement_fills_the_form() {
    let app = app();
    let fill = app.read_mortgage_statement(STATEMENT.as_bytes()).unwrap();
    assert_eq!(fill.owed_cents, Some(28_083_325));
    assert_eq!(fill.details.apr_bp, Some(650));
    assert_eq!(fill.details.payment_cents, Some(189_621));
    assert_eq!(fill.details.original_cents, Some(30_000_000));
    assert_eq!(fill.details.months_left, Some(300));
    assert_eq!(fill.details.property_tax_cents, 40_000);
    assert_eq!(fill.details.insurance_cents, 15_000);
    assert!(fill.details.escrowed);
    assert_eq!(fill.name, "Mortgage on 12 Example Lane, Springfield");
    assert!(fill.found.contains(&"rate".to_string()));
    // The filled details work the loan out and add cleanly.
    let s = summarize(&fill.details, fill.owed_cents, None, today());
    assert!(s.complete);
    assert_eq!(s.payoff_month.as_deref(), Some("2051-12"));
}

#[test]
fn an_adjustable_statement_and_one_lump_of_escrow() {
    let text = "Mortgage\nInterest Rate (Until 01/01/2029) 5.250%\nFirst Payment Date 01/01/2022\nMaturity Date 12/01/2051\nPrincipal Balance $250,000.00\nEscrow $500.00\nRegular Monthly Payment $1,900.00\n";
    let fill = app().read_mortgage_statement(text.as_bytes()).unwrap();
    let arm = fill.details.arm.unwrap();
    assert_eq!(arm.fixed_months, 84);
    assert_eq!(arm.expected_bp, 525);
    assert_eq!(fill.details.first_payment.as_deref(), Some("2022-01"));
    assert_eq!(fill.details.term_months, Some(360));
    assert_eq!(fill.details.property_tax_cents, 50_000);
    assert_eq!(fill.details.payment_cents, Some(140_000));
    assert!(fill.notes.iter().any(|n| n.contains("one amount")));
    assert!(fill.notes.iter().any(|n| n.contains("2029-01")));
}

#[test]
fn a_file_that_isnt_a_statement_says_so() {
    let app = app();
    let fill = app
        .read_mortgage_statement(b"Grocery list\nmilk\neggs\n")
        .unwrap();
    assert!(fill.notes[0].contains("doesn't look like"));
    assert!(app.read_mortgage_statement(b"\0\0\0\0").is_err());
}
