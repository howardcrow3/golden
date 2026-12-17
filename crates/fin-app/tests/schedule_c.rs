//! Schedule C summary and quarterly estimate: only Business lines count, each category lands on
//! one line, meals count at half, and the estimate shows both profit numbers.
use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}
fn today() -> NaiveDate {
    d(2026, 7, 1)
}

fn line_id(app: &App, payee: &str) -> i64 {
    app.all_transactions("2026-01-01", "2026-12-31")
        .unwrap()
        .into_iter()
        .find(|t| t.payee.contains(payee))
        .unwrap()
        .id
}

/// A personal checking account, and a business card and business checking.
fn business() -> App {
    business_on(today)
}

fn business_on(clock: fn() -> NaiveDate) -> App {
    let mut app = App::in_memory()
        .unwrap()
        .with_clock(clock)
        .with_sample_household();
    let home = "Date,Description,Amount\n\
        03/01/2026,ACME PAYROLL,4000.00\n\
        03/04/2026,COSTCO WHOLESALE,-210.00\n\
        03/08/2026,OLIVE GARDEN,-80.00\n";
    let biz = "Date,Description,Amount\n\
        02/06/2026,CLIENT INVOICE 1042,9000.00\n\
        05/06/2026,CLIENT INVOICE 1077,6000.00\n\
        02/10/2026,OWNER DRAW,-2000.00\n";
    let card = "Date,Description,Amount\n\
        02/05/2026,ADOBE CREATIVE CLOUD,-59.99\n\
        03/09/2026,GOOGLE ADS,-300.00\n\
        04/12/2026,CLIENT LUNCH BISTRO,-120.00\n\
        06/01/2026,DELTA AIR LINES,-450.00\n";
    app.import_statement(home.as_bytes(), "Checking", "checking")
        .unwrap();
    app.import_statement(biz.as_bytes(), "Biz checking", "checking")
        .unwrap();
    app.import_statement(card.as_bytes(), "Biz card", "credit")
        .unwrap();
    app.set_business_enabled(true).unwrap();
    for a in app.accounts().unwrap() {
        if a.name.starts_with("Biz") {
            app.set_account_side(a.id, "business").unwrap();
        }
    }
    for (payee, c) in [
        ("CLIENT INVOICE 1042", "Business income"),
        ("CLIENT INVOICE 1077", "Business income"),
        ("OWNER DRAW", "Transfer"),
        ("ADOBE", "Software"),
        ("GOOGLE ADS", "Advertising"),
        ("CLIENT LUNCH", "Business meals"),
        ("DELTA", "Business travel"),
        ("OLIVE GARDEN", "Dining"),
    ] {
        let id = line_id(&app, payee);
        app.set_category(id, c, false).unwrap();
    }
    app
}

#[test]
fn business_lines_land_on_schedule_c_lines_and_meals_count_half() {
    let app = business();
    let sc = app.schedule_c(2026).unwrap();
    assert_eq!(sc.gross_receipts_cents, 1_500_000);
    let line = |code: &str| sc.lines.iter().find(|l| l.line == code).unwrap();
    assert_eq!(line("8").cents, 30_000);
    assert_eq!(line("18").cents, 5_999);
    assert_eq!(line("24a").cents, 45_000);
    assert_eq!(line("24b").cents, 12_000);
    assert_eq!(line("24b").deductible_cents, 6_000);
    // Personal dining and the owner draw (a transfer) are not business costs.
    assert!(sc
        .lines
        .iter()
        .all(|l| l.categories.iter().all(|c| c.category != "Dining")));
    assert_eq!(sc.expenses_cents, 30_000 + 5_999 + 45_000 + 6_000);
    assert_eq!(sc.net_profit_cents, 1_500_000 - sc.expenses_cents);
}

#[test]
fn schedule_c_spending_matches_the_business_side_to_the_cent() {
    let app = business();
    let sc = app.schedule_c(2026).unwrap();
    let side: i64 = app
        .side_categories(d(2026, 3, 1), "year", false, Some("business"))
        .unwrap()
        .iter()
        .map(|c| c.cents)
        .sum();
    assert_eq!(sc.lines.iter().map(|l| l.cents).sum::<i64>(), side);
    let income: i64 = app
        .side_categories(d(2026, 3, 1), "year", true, Some("business"))
        .unwrap()
        .iter()
        .map(|c| c.cents)
        .sum();
    assert_eq!(sc.gross_receipts_cents, income);
}

#[test]
fn a_category_can_be_moved_to_another_line_and_back() {
    let app = business();
    app.set_schedule_c_line("Software", Some("22")).unwrap();
    let sc = app.schedule_c(2026).unwrap();
    assert!(sc.lines.iter().all(|l| l.line != "18"));
    assert_eq!(
        sc.lines.iter().find(|l| l.line == "22").unwrap().cents,
        5_999
    );
    app.set_schedule_c_line("Software", None).unwrap();
    let sc = app.schedule_c(2026).unwrap();
    assert!(sc.lines.iter().any(|l| l.line == "18"));
    assert!(app.set_schedule_c_line("Software", Some("99")).is_err());
    assert!(app.set_schedule_c_line(" ", Some("18")).is_err());
}

#[test]
fn the_line_choices_survive_a_backup() {
    let app = business();
    app.set_schedule_c_line("Software", Some("22")).unwrap();
    let json = app.backup_json().unwrap();
    assert!(json.contains("schedule_c_map"));
    let mut fresh = App::in_memory()
        .unwrap()
        .with_clock(today)
        .with_sample_household();
    fresh.restore_backup(&json).unwrap();
    assert_eq!(
        fresh.schedule_c_map().get("Software").map(String::as_str),
        Some("22")
    );
}

#[test]
fn the_quarterly_estimate_stretches_profit_to_a_year_and_shows_the_plan_beside_it() {
    let app = business();
    let q = app.quarterly_estimate().unwrap();
    assert_eq!(q.year, 2026);
    assert_eq!(q.days_counted, 182);
    let sc = app.schedule_c(2026).unwrap();
    assert_eq!(q.profit_so_far_cents, sc.net_profit_cents);
    assert_eq!(
        q.from_transactions.profit_cents,
        sc.net_profit_cents * 365 / 182
    );
    assert!(q.from_transactions.se_tax_cents > 0);
    assert!(q.from_transactions.federal_cents > 0);
    // Texas has no income tax.
    assert_eq!(q.from_transactions.state_cents, 0);
    assert_eq!((q.next_payment, q.next_due.as_str()), (3, "2026-09-15"));
    // The sample plan has no business income.
    assert!(q.from_plan.is_none());

    let mut h = app.household().unwrap();
    let mut s = h.streams[0].clone();
    s.label = "Studio".into();
    s.annual_cents = 4_000_000;
    s.self_employed = true;
    s.contribution_cents = 0;
    s.hsa_cents = 0;
    h.streams.push(s);
    app.save_household(&h).unwrap();
    let q = app.quarterly_estimate().unwrap();
    let plan = q.from_plan.unwrap();
    assert_eq!(plan.profit_cents, 4_000_000);
    assert!(plan.total_cents > 0);
    // Business income in the plan is not counted again as wages.
    assert_eq!(q.wages_cents, 18_000_000 - 2_350_000);
}

#[test]
fn estimated_payments_count_once_come_off_what_is_due_and_are_not_a_business_cost() {
    let mut app = business();
    let before = app.schedule_c(2026).unwrap();
    let q0 = app.quarterly_estimate().unwrap();
    let pay = "Date,Description,Amount\n04/15/2026,IRS USATAXPYMT 2706,-1500.00\n";
    app.import_statement(pay.as_bytes(), "Biz checking", "checking")
        .unwrap();

    let found = app.found_estimated_payments(2026).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].cents, found[0].kind.as_str()),
        (150_000, "federal")
    );
    app.add_estimated_payment(
        2026,
        &found[0].day,
        found[0].cents,
        "federal",
        Some(found[0].txn_id),
    )
    .unwrap();
    // Counted once only, and no longer offered.
    assert!(app
        .add_estimated_payment(
            2026,
            "2026-04-15",
            150_000,
            "federal",
            Some(found[0].txn_id)
        )
        .is_err());
    assert!(app.found_estimated_payments(2026).unwrap().is_empty());
    // Filed as Estimated tax, which Schedule C leaves out.
    let after = app.schedule_c(2026).unwrap();
    assert_eq!(after.net_profit_cents, before.net_profit_cents);

    let typed = app
        .add_estimated_payment(2026, "2026-06-15", 20_000, "state", None)
        .unwrap();
    assert_eq!(app.paid_for_year(2026), (150_000, 20_000));
    let q = app.quarterly_estimate().unwrap();
    assert_eq!(
        (q.paid_federal_cents, q.paid_state_cents),
        (150_000, 20_000)
    );
    let t = &q.from_transactions;
    let federal = t.se_tax_cents + t.federal_cents;
    assert_eq!(
        t.next_federal_cents,
        ((federal * 3 + 3) / 4 - 150_000).max(0)
    );
    assert!(t.next_federal_cents < q0.from_transactions.next_federal_cents);
    assert_eq!(
        t.left_cents,
        (federal - 150_000).max(0) + (t.state_cents - 20_000).max(0)
    );

    // Payments survive a backup, and one can be taken back.
    let json = app.backup_json().unwrap();
    let mut fresh = App::in_memory()
        .unwrap()
        .with_clock(today)
        .with_sample_household();
    fresh.restore_backup(&json).unwrap();
    assert_eq!(fresh.estimated_payments(2026).len(), 2);
    app.remove_estimated_payment(typed.id).unwrap();
    assert_eq!(app.paid_for_year(2026), (150_000, 0));
    assert!(app.remove_estimated_payment(typed.id).is_err());
}

#[test]
fn bad_payments_are_refused() {
    let app = business();
    assert!(app
        .add_estimated_payment(2026, "04/15/2026", 100, "federal", None)
        .is_err());
    assert!(app
        .add_estimated_payment(2026, "2026-04-15", 0, "federal", None)
        .is_err());
    assert!(app
        .add_estimated_payment(2026, "2026-04-15", 100, "city", None)
        .is_err());
    assert!(app.estimated_payments(2026).is_empty());
}

#[test]
fn last_years_tax_sets_a_safe_harbor_for_a_household_with_no_wages() {
    let app = business();
    let mut h = app.household().unwrap();
    h.streams.retain(|s| s.self_employed);
    app.save_household(&h).unwrap();

    let q = app.quarterly_estimate().unwrap();
    assert_eq!(q.withheld_federal_cents, Some(0));
    assert_eq!(q.safe_harbor_rate, None);
    let t = &q.from_transactions;
    // With no wages, the business is the whole federal tax: 90% of it is due.
    assert_eq!(t.household_federal_cents, t.se_tax_cents + t.federal_cents);
    assert_eq!(
        t.required_federal_cents,
        (t.household_federal_cents * 9 + 9) / 10
    );

    app.set_prior_year_tax(Some(fin_app::schedule_c::PriorYearTax {
        total_tax_cents: 200_000,
        agi_cents: 4_000_000,
    }))
    .unwrap();
    let q = app.quarterly_estimate().unwrap();
    assert_eq!(q.safe_harbor_rate, Some(100));
    let t = &q.from_transactions;
    assert!(t.safe_harbor_used);
    assert_eq!(t.required_federal_cents, 200_000);
    // Payment 3 of 4: three quarters of $2,000.
    assert_eq!(t.next_federal_cents, 150_000);

    // Kept in a backup, and can be forgotten.
    assert!(app.backup_json().unwrap().contains("prior_year_tax"));
    assert!(app
        .set_prior_year_tax(Some(fin_app::schedule_c::PriorYearTax {
            total_tax_cents: -1,
            agi_cents: 0
        }))
        .is_err());
    app.set_prior_year_tax(None).unwrap();
    assert_eq!(app.prior_year_tax(), None);
}

#[test]
fn without_a_paystub_the_estimate_stays_on_the_business_tax() {
    let app = business();
    let q = app.quarterly_estimate().unwrap();
    // The sample plan has a job with no paystub read, so withholding isn't known.
    assert_eq!(q.withheld_federal_cents, None);
    let t = &q.from_transactions;
    assert_eq!(t.required_federal_cents, t.se_tax_cents + t.federal_cents);
}

/// A second person on the plan, born the same day as the first.
fn add_spouse(h: &mut fin_app::household::Household) {
    let mut p = h.people[0].clone();
    p.id = String::new();
    p.name = "Spouse".into();
    h.people.push(p);
}

#[test]
fn a_spouses_wages_do_not_use_up_the_owners_social_security_wage_base() {
    let app = business();
    let mut h = app.household().unwrap();
    add_spouse(&mut h);
    // The spouse earns $150,000 in wages; the owner has $100,000 of profit and no wages.
    h.streams[0].person = 1;
    h.streams[0].annual_cents = 15_000_000;
    h.streams[0].contribution_cents = 0;
    h.streams[0].hsa_cents = 0;
    let mut s = h.streams[0].clone();
    s.label = "Studio".into();
    s.person = 0;
    s.annual_cents = 10_000_000;
    s.self_employed = true;
    h.streams.push(s);
    app.save_household(&h).unwrap();
    let q = app.quarterly_estimate().unwrap();
    let plan = q.from_plan.unwrap();
    // 15.3% of 92.35% of $100,000: all of it under the owner's own wage base, and the
    // household's $242,350 is under the $250,000 additional Medicare threshold.
    assert_eq!(plan.se_tax_cents, 1_412_955);
}

#[test]
fn household_wages_still_count_toward_the_additional_medicare_threshold() {
    let app = business();
    let mut h = app.household().unwrap();
    add_spouse(&mut h);
    h.streams[0].person = 1;
    h.streams[0].annual_cents = 20_000_000;
    h.streams[0].contribution_cents = 0;
    h.streams[0].hsa_cents = 0;
    let mut s = h.streams[0].clone();
    s.label = "Studio".into();
    s.person = 0;
    s.annual_cents = 10_000_000;
    s.self_employed = true;
    h.streams.push(s);
    app.save_household(&h).unwrap();
    let plan = app.quarterly_estimate().unwrap().from_plan.unwrap();
    // $92,350 of earnings, $42,350 of it over $250,000 with the spouse's $200,000: 0.9% more.
    assert_eq!(plan.se_tax_cents, 1_412_955 + 38_115);
}

#[test]
fn a_401k_deferral_is_still_a_social_security_wage() {
    let app = business();
    let mut h = app.household().unwrap();
    // The owner earns $150,000 in wages and defers $23,500 to a 401(k); $5,000 of HSA saving
    // goes through a cafeteria plan, so it is not a payroll wage.
    h.streams[0].annual_cents = 15_000_000;
    h.streams[0].contribution_cents = 2_350_000;
    h.streams[0].hsa_cents = 500_000;
    let mut s = h.streams[0].clone();
    s.label = "Studio".into();
    s.annual_cents = 6_000_000;
    s.self_employed = true;
    s.contribution_cents = 0;
    s.hsa_cents = 0;
    h.streams.push(s);
    app.save_household(&h).unwrap();
    let q = app.quarterly_estimate().unwrap();
    // Income tax still sees wages less both.
    assert_eq!(q.wages_cents, 15_000_000 - 2_350_000 - 500_000);
    let plan = q.from_plan.unwrap();
    // $55,410 of earnings; Social Security only on the $39,500 left under the $184,500 base
    // after $145,000 of payroll wages (12.4% is $4,898); Medicare (2.9%) on all of it.
    assert_eq!(plan.se_tax_cents, 489_800 + 160_689);
}

#[test]
fn before_the_january_payment_the_estimate_is_still_for_last_year() {
    let app = business_on(|| d(2027, 1, 10));
    let q = app.quarterly_estimate().unwrap();
    assert_eq!(q.year, 2026);
    assert_eq!((q.next_payment, q.next_due.as_str()), (4, "2027-01-15"));
    // The whole of last year is in, so nothing is stretched.
    assert_eq!(q.days_counted, 365);
    let sc = app.schedule_c(2026).unwrap();
    assert_eq!(q.profit_so_far_cents, sc.net_profit_cents);
    assert_eq!(q.from_transactions.profit_cents, sc.net_profit_cents);
}

#[test]
fn a_moved_january_due_date_keeps_last_year_on_screen() {
    // January 15, 2028 is a Saturday and the 17th is Martin Luther King Jr. Day, so the last
    // 2027 payment is due on the 18th.
    let app = business_on(|| d(2028, 1, 17));
    let q = app.quarterly_estimate().unwrap();
    assert_eq!(q.year, 2027);
    assert_eq!((q.next_payment, q.next_due.as_str()), (4, "2028-01-18"));
    let app = business_on(|| d(2028, 1, 19));
    let q = app.quarterly_estimate().unwrap();
    assert_eq!(q.year, 2028);
    assert_eq!(q.next_payment, 1);
}

#[test]
fn withholding_from_a_job_with_an_end_year_counts_toward_the_safe_harbor() {
    let app = business();
    let mut h = app.household().unwrap();
    h.streams.clear();
    app.save_household(&h).unwrap();
    let stub = "Employer: Acme Corp
Pay Period Beginning: 10/01/2026
Pay Period Ending: 10/15/2026
Gross Pay 4,000.00
Federal Income Tax 420.00
State Income Tax 0.00
Social Security 248.00
Medicare 58.00
401(k) 320.00
Net Pay 2,954.00
";
    app.apply_paystub(stub, 0).unwrap();
    let mut h = app.household().unwrap();
    // The job ends in 2030 (a planned retirement).
    h.streams[0].end_year = Some(2030);
    app.save_household(&h).unwrap();
    let q = app.quarterly_estimate().unwrap();
    assert!(q.wages_cents > 0);
    assert_eq!(q.withheld_federal_cents, Some(42_000 * 24));
}
