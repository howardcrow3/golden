use fin_app::budget::TOTAL;
use fin_app::budget_fill::BudgetPick;
use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

/// History from mid-April (a partial first month) to December 2026.
fn csv() -> String {
    let mut s = String::from("Date,Description,Amount\n04/20/2026,CORNER GROCER,-999.00\n");
    for m in 5..=12 {
        // Groceries vary; the gym only some months; a transfer every month.
        s += &format!("{m:02}/03/2026,CORNER GROCER,-{}.00\n", 300 + m * 10);
        if m % 2 == 0 {
            s += &format!("{m:02}/05/2026,IRON GYM,-60.00\n");
        }
        s += &format!("{m:02}/06/2026,ACME PAYROLL,5000.00\n");
    }
    s
}

fn app() -> App {
    let mut a = App::in_memory().unwrap().with_clock(|| d(2026, 12, 9));
    a.import_statement(csv().as_bytes(), "Checking", "checking")
        .unwrap();
    let rows = a.transactions("2026-01-01", "2026-12-31", false).unwrap();
    let g = rows.iter().find(|r| r.payee == "CORNER GROCER").unwrap().id;
    a.set_category(g, "Groceries", true).unwrap();
    let gym = rows.iter().find(|r| r.payee == "IRON GYM").unwrap().id;
    a.set_category(gym, "Fitness", true).unwrap();
    a
}

#[test]
fn averages_the_last_six_whole_months() {
    let a = app();
    let f = a.budget_fill("2026-12-09", 6, None).unwrap();
    assert_eq!(f.months, 6);
    assert_eq!(f.from_month.as_deref(), Some("2026-06"));
    assert_eq!(f.to_month.as_deref(), Some("2026-11"));
    // Groceries June..November: 360..410 → average 385.
    let g = f.rows.iter().find(|r| r.category == "Groceries").unwrap();
    assert_eq!(g.average_cents, 38_500);
    assert_eq!(g.last_month_cents, 41_000);
    assert_eq!(g.months_with_spending, 6);
    // The gym in June, August, October: 180 over 6 months = 30.
    let gym = f.rows.iter().find(|r| r.category == "Fitness").unwrap();
    assert_eq!((gym.average_cents, gym.months_with_spending), (3_000, 3));
    assert_eq!(gym.last_month_cents, 0);
    assert_eq!(f.rows[0].category, "Groceries", "biggest first");
    assert!(f
        .rows
        .iter()
        .all(|r| r.category != "Salary" && r.category != "Income"));
    assert_eq!(f.total_average_cents, 41_500);
}

#[test]
fn a_partial_first_month_and_the_current_month_are_left_out() {
    let a = app();
    let f = a.budget_fill("2026-12-09", 24, None).unwrap();
    // May..November only: April starts on the 20th, December isn't over.
    assert_eq!(f.months, 7);
    assert_eq!(f.from_month.as_deref(), Some("2026-05"));
    let g = f.rows.iter().find(|r| r.category == "Groceries").unwrap();
    assert_eq!(g.average_cents, 38_000); // 350..410
}

#[test]
fn rounds_averages_up_to_whole_dollars() {
    let mut a = App::in_memory().unwrap().with_clock(|| d(2026, 12, 9));
    a.import_statement(
        b"Date,Description,Amount\n10/01/2026,CORNER CAFE,-10.01\n11/01/2026,CORNER CAFE,-10.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let id = a.transactions("2026-01-01", "2026-12-31", false).unwrap()[0].id;
    a.set_category(id, "Dining", true).unwrap();
    let f = a.budget_fill("2026-12-09", 3, None).unwrap();
    assert_eq!(f.rows[0].average_cents, 1_100);
}

#[test]
fn hidden_lines_and_transfers_do_not_raise_averages() {
    let mut a = app();
    let before = a
        .budget_fill("2026-12-09", 6, None)
        .unwrap()
        .total_average_cents;
    a.import_statement(
        b"Date,Description,Amount\n11/10/2026,ODD ONE OFF,-600.00\n11/11/2026,TO SAVINGS,-900.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let rows = a.transactions("2026-11-01", "2026-11-30", false).unwrap();
    let odd = rows.iter().find(|r| r.payee == "ODD ONE OFF").unwrap().id;
    a.set_category(odd, "Shopping", false).unwrap();
    a.set_hidden(odd, true).unwrap();
    let save = rows.iter().find(|r| r.payee == "TO SAVINGS").unwrap().id;
    a.set_category(save, "Transfer", false).unwrap();
    let after = a.budget_fill("2026-12-09", 6, None).unwrap();
    assert_eq!(after.total_average_cents, before);
}

#[test]
fn no_whole_month_yet_gives_an_empty_fill() {
    let mut a = App::in_memory().unwrap().with_clock(|| d(2026, 12, 9));
    let f = a.budget_fill("2026-12-09", 6, None).unwrap();
    assert_eq!((f.months, f.rows.len()), (0, 0));
    a.import_statement(
        b"Date,Description,Amount\n12/02/2026,CORNER CAFE,-10.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    assert_eq!(a.budget_fill("2026-12-09", 6, None).unwrap().months, 0);
    assert!(a.budget_fill("2026-12-09", 0, None).is_err());
    assert!(a.budget_fill("2026-12-09", 25, None).is_err());
}

#[test]
fn applying_sets_every_pick_and_optionally_the_total() {
    let a = app();
    a.set_budget("Fitness", 9_900).unwrap();
    let f = a.budget_fill("2026-12-09", 6, None).unwrap();
    assert_eq!(
        f.rows
            .iter()
            .find(|r| r.category == "Fitness")
            .unwrap()
            .current_cents,
        Some(9_900)
    );
    let picks: Vec<BudgetPick> = f
        .rows
        .iter()
        .map(|r| BudgetPick {
            category: r.category.clone(),
            monthly_cents: r.average_cents,
        })
        .collect();
    let b = a.apply_budget_fill(&picks, true, None).unwrap();
    assert_eq!(b.monthly["Groceries"], 38_500);
    assert_eq!(b.monthly["Fitness"], 3_000);
    assert_eq!(b.monthly[TOTAL], 41_500);
    // A zero pick removes that budget.
    let b = a
        .apply_budget_fill(
            &[BudgetPick {
                category: "Fitness".into(),
                monthly_cents: 0,
            }],
            false,
            None,
        )
        .unwrap();
    assert!(!b.monthly.contains_key("Fitness"));
    assert!(a
        .apply_budget_fill(
            &[BudgetPick {
                category: "Food".into(),
                monthly_cents: -1,
            }],
            false,
            None,
        )
        .is_err());
}
