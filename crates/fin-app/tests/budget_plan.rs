use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

/// December 2025 to December 2026: pay on the 1st, rent on the 3rd, groceries that vary,
/// car insurance every March since 2024, and one gift in June.
fn csv() -> String {
    let mut s = String::from("Date,Description,Amount\n");
    for m in 1..=12 {
        s += &format!("{m:02}/01/2026,ACME PAYROLL,5000.00\n");
        s += &format!("{m:02}/03/2026,OAK APARTMENTS LLC,-1500.00\n");
        s += &format!("{m:02}/09/2026,CORNER GROCER,-{}.00\n", 200 + m * 25);
    }
    s += "12/01/2025,ACME PAYROLL,5000.00\n12/03/2025,OAK APARTMENTS LLC,-1500.00\n12/09/2025,CORNER GROCER,-240.00\n";
    for y in 2024..=2026 {
        s += &format!("03/10/{y},SAFE AUTO CO,-600.00\n");
    }
    s += "06/12/2026,BOOK NOOK,-80.00\n";
    s
}

fn app() -> App {
    let mut a = App::in_memory().unwrap().with_clock(|| d(2026, 12, 15));
    a.import_statement(csv().as_bytes(), "Checking", "checking")
        .unwrap();
    let rows = a.transactions("2024-01-01", "2026-12-31", false).unwrap();
    for (payee, cat) in [
        ("ACME PAYROLL", "Paychecks"),
        ("OAK APARTMENTS LLC", "Rent"),
        ("CORNER GROCER", "Groceries"),
        ("SAFE AUTO CO", "Car insurance"),
        ("BOOK NOOK", "Gifts"),
    ] {
        for r in rows.iter().filter(|r| r.payee == payee) {
            a.set_category(r.id, cat, true).unwrap();
        }
    }
    a.set_budget("Groceries", 50_000).unwrap();
    a
}

fn row<'a>(
    g: &'a fin_app::budget_plan::BudgetGrid,
    cat: &str,
) -> &'a fin_app::budget_plan::GridRow {
    g.rows
        .iter()
        .find(|r| r.category == cat)
        .unwrap_or_else(|| panic!("no row {cat}"))
}

#[test]
fn months_show_actuals_behind_and_plans_ahead() {
    let a = app();
    let g = a.budget_grid("2026-10", "month", 6, None).unwrap();
    assert_eq!(
        g.periods,
        ["2026-10", "2026-11", "2026-12", "2027-01", "2027-02", "2027-03"]
    );
    assert_eq!(g.current, 2);
    let pay = row(&g, "Paychecks");
    assert_eq!(pay.group, "income");
    assert_eq!(pay.due_day, Some(1));
    assert_eq!(pay.cells[0].actual_cents, 500_000);
    // Ahead, the paycheck is planned from the recurring item.
    assert_eq!(pay.cells[3].actual_cents, 0);
    assert_eq!(pay.cells[3].planned_cents, 500_000);
    assert_eq!(pay.cells[3].source, "recurring");
    let rent = row(&g, "Rent");
    assert_eq!(rent.group, "fixed");
    assert_eq!(rent.due_day, Some(3));
    assert_eq!(rent.cells[4].planned_cents, 150_000);
    // A monthly budget wins over recurring items.
    let groceries = row(&g, "Groceries");
    assert_eq!(groceries.cells[5].planned_cents, 50_000);
    assert_eq!(groceries.cells[5].source, "budget");
    assert_eq!(groceries.cells[0].actual_cents, 200 * 100 + 10 * 2500);
    // Yearly insurance lands in March only.
    let ins = row(&g, "Car insurance");
    assert_eq!(ins.group, "nonMonthly");
    let planned: Vec<i64> = ins.cells.iter().map(|c| c.planned_cents).collect();
    assert_eq!(planned, [0, 0, 0, 0, 0, 60_000]);
    // Income first, then fixed bills by due day.
    assert_eq!(g.rows[0].category, "Paychecks");
}

#[test]
fn unplanned_spending_is_unbudgeted() {
    let a = app();
    let g = a.budget_grid("2026-06", "month", 2, None).unwrap();
    let gifts = row(&g, "Gifts");
    assert!(!gifts.budgeted);
    assert_eq!(gifts.cells[0].actual_cents, 8_000);
    assert!(row(&g, "Rent").budgeted);
}

#[test]
fn single_months_can_be_set_and_cleared() {
    let a = app();
    a.set_budget_months(
        "Groceries",
        &["2027-02".into(), "2027-03".into()],
        Some(70_000),
        None,
    )
    .unwrap();
    let g = a.budget_grid("2027-01", "month", 3, None).unwrap();
    let c: Vec<(i64, &str)> = row(&g, "Groceries")
        .cells
        .iter()
        .map(|c| (c.planned_cents, c.source.as_str()))
        .collect();
    assert_eq!(c, [(50_000, "budget"), (70_000, "set"), (70_000, "set")]);
    a.set_budget_months("Groceries", &["2027-02".into()], None, None)
        .unwrap();
    let g = a.budget_grid("2027-02", "month", 1, None).unwrap();
    assert_eq!(row(&g, "Groceries").cells[0].planned_cents, 50_000);
    assert!(a
        .set_budget_months("Groceries", &["2027-13".into()], Some(1), None)
        .is_err());
    assert!(a
        .set_budget_months("Groceries", &["2027-01".into()], Some(-1), None)
        .is_err());
    a.set_planned_income("Paychecks", 520_000, None).unwrap();
    let g = a.budget_grid("2027-01", "month", 1, None).unwrap();
    assert_eq!(row(&g, "Paychecks").cells[0].planned_cents, 520_000);
    assert_eq!(row(&g, "Paychecks").cells[0].source, "budget");
}

#[test]
fn years_add_up_their_months() {
    let a = app();
    let g = a.budget_grid("2026", "year", 2, None).unwrap();
    assert_eq!(g.periods, ["2026", "2027"]);
    assert_eq!(g.current, 0);
    let pay = row(&g, "Paychecks");
    assert_eq!(pay.cells[0].actual_cents, 12 * 500_000);
    assert_eq!(pay.cells[1].planned_cents, 12 * 500_000);
    assert_eq!(row(&g, "Car insurance").cells[1].planned_cents, 60_000);
    assert!(a.budget_grid("2026", "year", 11, None).is_err());
    assert!(a.budget_grid("2026", "week", 2, None).is_err());
}

#[test]
fn an_alternate_plan_keeps_its_own_months() {
    let a = app();
    a.set_budget_months("Groceries", &["2027-02".into()], Some(60_000), None)
        .unwrap();
    let alt = a.new_plan("Tighter").unwrap();
    a.set_active_plan(Some(alt.id)).unwrap();
    // The alternate starts as the Base plan does.
    let g = a.budget_grid("2027-02", "month", 1, None).unwrap();
    assert_eq!(row(&g, "Groceries").cells[0].planned_cents, 60_000);
    a.set_budget_months("Groceries", &["2027-02".into()], Some(40_000), None)
        .unwrap();
    let g = a.budget_grid("2027-02", "month", 1, None).unwrap();
    assert_eq!(row(&g, "Groceries").cells[0].planned_cents, 40_000);
    // The Base plan is unchanged, and later Base edits still reach the alternate.
    a.set_active_plan(None).unwrap();
    let g = a.budget_grid("2027-02", "month", 1, None).unwrap();
    assert_eq!(row(&g, "Groceries").cells[0].planned_cents, 60_000);
    a.set_budget_months("Groceries", &["2027-03".into()], Some(55_000), None)
        .unwrap();
    a.set_active_plan(Some(alt.id)).unwrap();
    let g = a.budget_grid("2027-02", "month", 2, None).unwrap();
    let c: Vec<i64> = row(&g, "Groceries")
        .cells
        .iter()
        .map(|c| c.planned_cents)
        .collect();
    assert_eq!(c, [40_000, 55_000]);
}
