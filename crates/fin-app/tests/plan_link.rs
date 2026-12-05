//! Plan from the books: business profit becomes self-employed income, and Personal spending
//! alone becomes plan spending, so business costs are never counted twice.
use fin_app::App;
use fin_core::NaiveDate;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 5).unwrap()
}

/// Two months of statements: personal checking, and a business card and checking.
fn books(business: bool) -> App {
    let mut app = App::in_memory().unwrap().with_clock(today);
    let home = "Date,Description,Amount\n\
        10/01/2026,ACME PAYROLL,4000.00\n\
        10/04/2026,COSTCO WHOLESALE,-1000.00\n\
        11/04/2026,COSTCO WHOLESALE,-1000.00\n\
        12/02/2026,COSTCO WHOLESALE,-999.00\n";
    let biz = "Date,Description,Amount\n\
        10/06/2026,CLIENT INVOICE 1042,3000.00\n\
        11/06/2026,CLIENT INVOICE 1077,3000.00\n\
        11/09/2026,ADOBE CREATIVE CLOUD,-500.00\n";
    app.import_statement(home.as_bytes(), "Checking", "checking")
        .unwrap();
    app.import_statement(biz.as_bytes(), "Biz checking", "checking")
        .unwrap();
    if business {
        app.set_business_enabled(true).unwrap();
        let id = app
            .accounts()
            .unwrap()
            .into_iter()
            .find(|a| a.name == "Biz checking")
            .unwrap()
            .id;
        app.set_account_side(id, "business").unwrap();
    }
    app
}

#[test]
fn business_mode_offers_profit_and_personal_spending_only() {
    let app = books(true);
    let b = app.plan_from_books().unwrap();
    assert_eq!(
        (b.from.as_str(), b.to.as_str()),
        ("2025-12-01", "2026-11-30")
    );
    assert_eq!(b.months_with_data, 2);
    // $2,000 personal over 2 months; December is not a full month yet.
    assert_eq!(b.spending_cents, Some(1_200_000));
    // ($6,000 - $500) over 2 months.
    assert_eq!(b.business_profit_cents, Some(3_300_000));
    assert_eq!(b.plan_business_cents, None);
}

#[test]
fn without_business_mode_spending_is_the_whole_household_and_no_profit_is_offered() {
    let app = books(false);
    let b = app.plan_from_books().unwrap();
    assert_eq!(b.spending_cents, Some(1_500_000));
    assert_eq!(b.business_profit_cents, None);
    assert!(app.use_books_business().is_err());
}

#[test]
fn accepting_puts_the_numbers_in_the_plan_once() {
    let app = books(true);
    assert_eq!(app.use_books_spending().unwrap(), 1_200_000);
    assert_eq!(app.household().unwrap().spending_cents, 1_200_000);
    assert_eq!(app.use_books_business().unwrap(), 3_300_000);
    // Taking it again updates the same stream rather than adding a second business.
    app.use_books_business().unwrap();
    let h = app.household().unwrap();
    let se: Vec<_> = h.streams.iter().filter(|s| s.self_employed).collect();
    assert_eq!(se.len(), 1);
    assert_eq!(se[0].annual_cents, 3_300_000);
    assert_eq!(
        app.plan_from_books().unwrap().plan_business_cents,
        Some(3_300_000)
    );
    // The quarterly estimate now shows the plan's number beside the statements'.
    let q = app.quarterly_estimate().unwrap();
    assert_eq!(q.from_plan.unwrap().profit_cents, 3_300_000);
}

#[test]
fn an_empty_book_offers_nothing() {
    let app = App::in_memory().unwrap().with_clock(today);
    let b = app.plan_from_books().unwrap();
    assert_eq!((b.months_with_data, b.spending_cents), (0, None));
    assert!(app.use_books_spending().is_err());
}

#[test]
fn estimated_tax_paid_from_the_business_is_not_a_business_cost() {
    let mut app = books(true);
    app.import_statement(
        b"Date,Description,Amount\n11/15/2026,IRS USATAXPYMT,-800.00\n",
        "Biz checking",
        "checking",
    )
    .unwrap();
    let id = app
        .all_transactions("2026-01-01", "2026-12-31")
        .unwrap()
        .into_iter()
        .find(|t| t.payee.starts_with("IRS"))
        .unwrap()
        .id;
    app.set_category(id, "Estimated tax", false).unwrap();
    // Still ($6,000 - $500) over 2 months, as Schedule C counts it.
    assert_eq!(
        app.plan_from_books().unwrap().business_profit_cents,
        Some(3_300_000)
    );
    assert_eq!(app.use_books_business().unwrap(), 3_300_000);
}
