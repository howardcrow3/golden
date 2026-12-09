use fin_app::household::Household;
use fin_app::App;
use fin_core::NaiveDate;
use fin_plan::quickplan;

fn app() -> App {
    App::in_memory()
        .unwrap()
        .with_clock(|| NaiveDate::from_ymd_opt(2026, 12, 9).unwrap())
}

#[test]
fn prefill_starts_from_accounts_and_statements() {
    let mut a = app();
    let mut csv = String::from("Date,Description,Amount\n");
    for m in 6..=11 {
        csv += &format!("{m:02}/03/2026,CORNER GROCER,-1000.00\n");
        csv += &format!("{m:02}/04/2026,ACME PAYROLL,3000.00\n");
    }
    a.import_statement(csv.as_bytes(), "Everyday", "checking")
        .unwrap();
    a.import_statement(
        b"Date,Description,Amount\n11/01/2026,CONTRIBUTION,25000.00\n",
        "Work 401(k)",
        "retirement",
    )
    .unwrap();
    a.import_statement(
        b"Date,Description,Amount\n11/01/2026,CONTRIBUTION,7000.00\n",
        "Roth IRA",
        "retirement",
    )
    .unwrap();
    a.import_statement(
        b"Date,Description,Amount\n11/02/2026,COFFEE,-40.00\n",
        "Visa",
        "credit",
    )
    .unwrap();
    let p = a.interview_prefill().unwrap();
    assert_eq!(p.cash_cents, 1_200_000);
    assert_eq!(p.traditional_cents, 2_500_000);
    assert_eq!(p.roth_cents, 700_000);
    assert_eq!(p.taxable_cents, 0);
    assert_eq!(p.debts_cents, 4_000);
    assert_eq!(p.accounts.len(), 3, "the card is a debt, not savings");
    assert_eq!(p.spending_months, 6);
    // $6,000 + the $40 card line over 6 months, as a year.
    assert_eq!(p.spending_cents, Some(1_208_000));
}

#[test]
fn prefill_with_nothing_imported_is_empty() {
    let p = app().interview_prefill().unwrap();
    assert_eq!(
        p.cash_cents + p.taxable_cents + p.traditional_cents + p.roth_cents,
        0
    );
    assert_eq!(p.spending_cents, None);
}

#[test]
fn preview_runs_an_unsaved_household_without_saving_it() {
    let a = app();
    let mut h = Household::sample();
    h.spending_cents = 6_000_000;
    let (plan, picks) = a.preview_household(&h).unwrap();
    let r = quickplan::run_plan(&plan, &picks, 100).unwrap();
    assert!(r.success_rate > 0.0);
    assert!(!a.household_is_saved().unwrap());
    // Spending more can only lower the chance.
    h.spending_cents = 30_000_000;
    let (plan, picks) = a.preview_household(&h).unwrap();
    let worse = quickplan::run_plan(&plan, &picks, 100).unwrap();
    assert!(worse.success_rate <= r.success_rate);
}

#[test]
fn preview_refuses_a_household_that_cannot_run() {
    let a = app();
    let mut h = Household::sample();
    h.people[0].birth_date = "not a date".into();
    assert!(a.preview_household(&h).is_err());
}
