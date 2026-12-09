use fin_app::needs_wants::guess_need;
use fin_app::App;
use fin_core::NaiveDate;
use fin_plan::projection::SpendingRule;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

/// Six whole months (June to November 2026) of rent, groceries and eating out.
fn app() -> App {
    let mut s = String::from("Date,Description,Amount\n");
    for m in 6..=11 {
        s += &format!("{m:02}/01/2026,OAK APARTMENTS LLC,-1500.00\n");
        s += &format!("{m:02}/03/2026,CORNER GROCER,-400.00\n");
        s += &format!("{m:02}/09/2026,BISTRO NOVA,-100.00\n");
    }
    let mut a = App::in_memory().unwrap().with_clock(|| d(2026, 12, 9));
    a.import_statement(s.as_bytes(), "Checking", "checking")
        .unwrap();
    let rows = a.transactions("2026-01-01", "2026-12-31", false).unwrap();
    for (payee, cat) in [
        ("OAK APARTMENTS LLC", "Rent"),
        ("CORNER GROCER", "Groceries"),
        ("BISTRO NOVA", "Dining out"),
    ] {
        let id = rows.iter().find(|r| r.payee == payee).unwrap().id;
        a.set_category(id, cat, true).unwrap();
    }
    a
}

#[test]
fn guesses_needs_from_the_category_name() {
    assert!(guess_need("Rent"));
    assert!(guess_need("Groceries"));
    assert!(guess_need("Health insurance"));
    assert!(!guess_need("Dining out"));
    assert!(!guess_need("Travel"));
    assert!(!guess_need("Taxi"));
}

#[test]
fn splits_a_year_of_spending_into_needs_and_wants() {
    let a = app();
    let nw = a.needs_wants("2026-12-09").unwrap();
    assert_eq!(nw.months, 6);
    // Six months scaled to a year.
    assert_eq!(nw.needs_cents, (150_000 + 40_000) * 12);
    assert_eq!(nw.wants_cents, 10_000 * 12);
    assert_eq!(nw.rows[0].category, "Rent");
    assert!(nw.rows.iter().all(|r| r.guessed));
}

#[test]
fn the_persons_choice_is_kept_and_can_be_cleared() {
    let mut a = app();
    a.set_category_need("Dining out", Some(true)).unwrap();
    let nw = a.needs_wants("2026-12-09").unwrap();
    assert_eq!(nw.wants_cents, 0);
    let dining = nw.rows.iter().find(|r| r.category == "Dining out").unwrap();
    assert!(dining.need && !dining.guessed);
    a.set_category_need("Dining out", None).unwrap();
    assert_eq!(a.needs_wants("2026-12-09").unwrap().wants_cents, 120_000);
    assert!(a.set_category_need(" ", Some(true)).is_err());
}

#[test]
fn needs_become_the_floor_for_guardrails_and_the_four_percent_rule() {
    let a = app();
    let mut h = a.household().unwrap();
    h.spending_rule = "guardrails".into();
    h.needs_cents = Some(4_000_000);
    let today = d(2026, 12, 9);
    match h.plan_input(today).unwrap().spending_rule {
        SpendingRule::Guardrails { floor, .. } => assert_eq!(floor.cents(), 4_000_000),
        other => panic!("{other:?}"),
    }
    h.spending_rule = "percent".into();
    match h.plan_input(today).unwrap().spending_rule {
        SpendingRule::PercentOfPortfolio { floor, .. } => assert_eq!(floor.cents(), 4_000_000),
        other => panic!("{other:?}"),
    }
    // Saved and read back.
    h.spending_rule = "guardrails".into();
    a.save_household(&h).unwrap();
    assert_eq!(a.household().unwrap().needs_cents, Some(4_000_000));
}

#[test]
fn no_history_means_nothing_to_split() {
    let a = App::in_memory().unwrap();
    let nw = a.needs_wants("2026-12-09").unwrap();
    assert_eq!((nw.months, nw.needs_cents, nw.wants_cents), (0, 0, 0));
}
