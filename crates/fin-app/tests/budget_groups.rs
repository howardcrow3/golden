use fin_app::budget_groups::{guess_kind, BudgetKind};
use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

/// January to December 2026: rent every month, groceries that vary, insurance twice a year.
fn csv() -> String {
    let mut s = String::from("Date,Description,Amount\n");
    for m in 1..=12 {
        s += &format!("{m:02}/01/2026,OAK APARTMENTS LLC,-1500.00\n");
        s += &format!("{m:02}/03/2026,CORNER GROCER,-{}.00\n", 200 + m * 25);
        if m == 3 || m == 9 {
            s += &format!("{m:02}/10/2026,SAFE AUTO CO,-600.00\n");
        }
    }
    s
}

fn app() -> App {
    let mut a = App::in_memory().unwrap().with_clock(|| d(2026, 12, 20));
    a.import_statement(csv().as_bytes(), "Checking", "checking")
        .unwrap();
    let rows = a.transactions("2026-01-01", "2026-12-31", false).unwrap();
    for (payee, cat) in [
        ("OAK APARTMENTS LLC", "Rent"),
        ("CORNER GROCER", "Groceries"),
        ("SAFE AUTO CO", "Car insurance"),
    ] {
        let id = rows.iter().find(|r| r.payee == payee).unwrap().id;
        a.set_category(id, cat, true).unwrap();
    }
    a.set_budget("Rent", 150_000).unwrap();
    a.set_budget("Groceries", 50_000).unwrap();
    a.set_budget("Car insurance", 10_000).unwrap();
    a
}

#[test]
fn guesses_from_the_shape_of_monthly_spending() {
    assert_eq!(
        guess_kind(&[100, 100]),
        BudgetKind::Flexible,
        "too little history"
    );
    assert_eq!(guess_kind(&[5_000, 5_000, 5_050, 5_000]), BudgetKind::Fixed);
    assert_eq!(
        guess_kind(&[5_000, 9_000, 3_000, 5_000]),
        BudgetKind::Flexible
    );
    assert_eq!(guess_kind(&[0, 0, 60_000, 0, 0, 0]), BudgetKind::NonMonthly);
    assert_eq!(guess_kind(&[5_000, 0, 5_000, 5_000]), BudgetKind::Flexible);
}

#[test]
fn groups_budgets_as_fixed_flexible_and_non_monthly() {
    let a = app();
    let g = a.budget_groups("2026-12-20", None).unwrap();
    let kinds: Vec<_> = g.iter().map(|x| (x.label.as_str(), x.rows.len())).collect();
    assert_eq!(
        kinds,
        vec![("Fixed", 1), ("Flexible", 1), ("Non-monthly", 1)]
    );
    let fixed = &g[0];
    assert_eq!(fixed.rows[0].category, "Rent");
    assert!(fixed.rows[0].guessed);
    assert_eq!(fixed.spent_cents, 150_000);
    let flex = &g[1].rows[0];
    assert_eq!(flex.category, "Groceries");
    assert_eq!(flex.spent_cents, 50_000);
    // Insurance: the year so far, since one month says little.
    let ins = &g[2].rows[0];
    assert_eq!(ins.year_budget_cents, 120_000);
    assert_eq!(ins.year_spent_cents, 120_000);
    assert_eq!(ins.spent_cents, 0);
}

#[test]
fn the_persons_choice_wins_and_can_be_cleared() {
    let mut a = app();
    a.set_budget_kind("Groceries", "fixed").unwrap();
    let g = a.budget_groups("2026-12-20", None).unwrap();
    assert_eq!(g[0].label, "Fixed");
    let groc = g[0]
        .rows
        .iter()
        .find(|r| r.category == "Groceries")
        .unwrap();
    assert!(!groc.guessed);
    assert_eq!(g[0].budget_cents, 200_000);
    assert!(a
        .budget_groups("2026-12-20", None)
        .unwrap()
        .iter()
        .all(|x| x.label != "Flexible"));
    a.set_budget_kind("Groceries", "").unwrap();
    let g = a.budget_groups("2026-12-20", None).unwrap();
    assert!(g.iter().any(|x| x.label == "Flexible"));
    assert!(a.set_budget_kind("Groceries", "sometimes").is_err());
    assert!(a.set_budget_kind(" ", "fixed").is_err());
}

#[test]
fn no_budgets_means_no_groups() {
    let a = App::in_memory().unwrap();
    assert!(a.budget_groups("2026-12-20", None).unwrap().is_empty());
}
