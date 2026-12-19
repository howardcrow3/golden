//! Subcategories: two levels, rolled up into parents everywhere, each dollar once.
use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn app() -> App {
    let mut a = App::in_memory().unwrap().with_clock(|| d(2026, 3, 20));
    let csv = "Date,Description,Amount\n\
               03/02/2026,WHOLE FOODS MARKET,-80.00\n\
               03/03/2026,TACO PLACE,-20.00\n\
               03/04/2026,PET STORE,-15.00\n\
               03/05/2026,ACME PAYROLL,2000.00\n";
    a.import_statement(csv.as_bytes(), "Checking", "checking")
        .unwrap();
    let rows = a.transactions("2026-01-01", "2026-12-31", false).unwrap();
    let id = |p: &str| rows.iter().find(|r| r.payee == p).unwrap().id;
    a.set_category(id("TACO PLACE"), "Dining out", true)
        .unwrap();
    a.set_category(id("PET STORE"), "Pets", true).unwrap();
    a
}

#[test]
fn starter_parents_roll_up_with_no_setup() {
    let a = app();
    let parents = a.category_parents();
    assert_eq!(parents.get("Groceries").map(String::as_str), Some("Food"));
    let o = a.category_overview("2026-03-20", "month", None).unwrap();
    let food = o.expense.iter().find(|n| n.name == "Food").unwrap();
    assert_eq!(food.cents, 10_000);
    assert_eq!(food.own_cents, 0);
    let kids: Vec<&str> = food.children.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(kids[..2], ["Groceries", "Dining out"]);
    // Each dollar once: 80 + 20 + 15.
    assert_eq!(o.spent_cents, 11_500);
    let top: i64 = o.expense.iter().map(|n| n.cents).sum();
    assert_eq!(top, 11_500);
    assert_eq!(o.income_cents, 200_000);
}

#[test]
fn zero_data_still_shows_the_tree() {
    let a = App::in_memory().unwrap().with_clock(|| d(2026, 3, 20));
    let o = a.category_overview("2026-03-20", "month", None).unwrap();
    assert_eq!(o.spent_cents, 0);
    let food = o.expense.iter().find(|n| n.name == "Food").unwrap();
    assert!(food.children.iter().any(|n| n.name == "Groceries"));
    assert!(o.excluded.iter().any(|n| n.name == "Transfer"));
}

#[test]
fn transfer_stays_excluded_once_lines_use_it() {
    let mut a = app();
    let rows = a.transactions("2026-01-01", "2026-12-31", false).unwrap();
    let id = rows.iter().find(|r| r.payee == "PET STORE").unwrap().id;
    a.set_category(id, "Transfer", false).unwrap();
    let o = a.category_overview("2026-03-20", "month", None).unwrap();
    assert!(o.excluded.iter().any(|n| n.name == "Transfer"));
    assert!(!o.expense.iter().any(|n| n.name == "Transfer"));
    assert_eq!(o.spent_cents, 10_000);
}

#[test]
fn a_parent_budget_covers_its_subcategories() {
    let a = app();
    a.set_budget("Food", 9_000).unwrap();
    a.set_budget("Groceries", 5_000).unwrap();
    let rows = a.budget_status("2026-03-20", "month").unwrap();
    let food = rows.iter().find(|r| r.category == "Food").unwrap();
    assert_eq!((food.spent_cents, food.remaining_cents), (10_000, -1_000));
    let g = rows.iter().find(|r| r.category == "Groceries").unwrap();
    assert_eq!(g.spent_cents, 8_000);
    // The overall budget counts each dollar once.
    a.set_budget("*", 50_000).unwrap();
    let rows = a.budget_status("2026-03-20", "month").unwrap();
    assert_eq!(rows[0].spent_cents, 11_500);
}

#[test]
fn a_parent_without_a_budget_shows_its_childrens_sum() {
    let a = app();
    a.set_budget("Groceries", 5_000).unwrap();
    a.set_budget("Dining out", 2_000).unwrap();
    a.set_budget("Pets", 1_000).unwrap();
    let o = a.category_overview("2026-03-20", "month", None).unwrap();
    let food = o.expense.iter().find(|n| n.name == "Food").unwrap();
    assert_eq!(
        (food.budget_cents, food.budget_from_children),
        (Some(7_000), true)
    );
    assert_eq!(o.budget_cents, 8_000);
    // A parent budget wins and child budgets inside it aren't added again.
    a.set_budget("Food", 6_000).unwrap();
    let o = a.category_overview("2026-03-20", "month", None).unwrap();
    assert_eq!(o.budget_cents, 7_000);
}

#[test]
fn two_levels_only_and_kinds_match() {
    let a = app();
    a.set_category_parent("Pets", Some("Home")).unwrap();
    assert_eq!(a.category_parents()["Pets"], "Home");
    // Groceries is a subcategory of Food: nothing can go under it.
    assert!(a.set_category_parent("Pets", Some("Groceries")).is_err());
    // Food has subcategories: it can't go under another.
    assert!(a.set_category_parent("Food", Some("Home")).is_err());
    assert!(a.set_category_parent("Salary", Some("Food")).is_err());
    assert!(a.set_category_parent("Pets", Some("Pets")).is_err());
    assert!(a.set_category_parent("Transfer", Some("Home")).is_err());
    // A new parent is made as a category of the child's kind.
    a.set_category_parent("Salary", Some("Work income"))
        .unwrap();
    let list = a.category_list().unwrap();
    let w = list.iter().find(|c| c.name == "Work income").unwrap();
    assert_eq!(w.kind, "income");
    assert_eq!(w.children, vec!["Salary".to_string()]);
    let o = a.category_overview("2026-03-20", "month", None).unwrap();
    let w = o.income.iter().find(|n| n.name == "Work income").unwrap();
    assert_eq!(w.cents, 200_000);
}

#[test]
fn moving_a_starter_child_to_the_top_sticks() {
    let a = app();
    a.set_category_parent("Groceries", None).unwrap();
    assert!(!a.category_parents().contains_key("Groceries"));
    let o = a.category_overview("2026-03-20", "month", None).unwrap();
    let food = o.expense.iter().find(|n| n.name == "Food").unwrap();
    assert_eq!(food.cents, 2_000);
    assert!(o
        .expense
        .iter()
        .any(|n| n.name == "Groceries" && n.cents == 8_000));
}

#[test]
fn renaming_a_parent_keeps_its_children() {
    let mut a = app();
    a.set_category_parent("Pets", Some("Animals")).unwrap();
    a.rename_category("Animals", "Critters").unwrap();
    assert_eq!(a.category_parents()["Pets"], "Critters");
}

#[test]
fn hidden_subcategory_is_excluded_from_totals() {
    let a = app();
    a.set_category_hidden("Dining out", true).unwrap();
    let o = a.category_overview("2026-03-20", "month", None).unwrap();
    let food = o.expense.iter().find(|n| n.name == "Food").unwrap();
    assert_eq!(food.cents, 8_000);
    assert_eq!(o.spent_cents, 9_500);
    assert!(o.excluded.iter().any(|n| n.name == "Dining out"));
}

#[test]
fn ask_rolls_a_parent_up() {
    let a = app();
    let ans = a.ask("how much did I spend on Food this month").unwrap();
    assert!(ans.text.contains("$100"), "{}", ans.text);
    assert!(ans.behind.iter().any(|t| t.payee == "TACO PLACE"));
    assert!(a.category_choices().unwrap().contains(&"Food".to_string()));
}

#[test]
fn drag_and_drop_moves_and_orders() {
    let a = app();
    // Dining out leaves Food for Fun, landing before Travel.
    let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    a.move_category(
        "Dining out",
        Some("Fun"),
        &names(&["Food", "Groceries", "Fun", "Dining out", "Travel", "Gifts"]),
    )
    .unwrap();
    assert_eq!(a.category_parents()["Dining out"], "Fun");
    let o = a.category_overview("2026-03-20", "month", None).unwrap();
    let fun = o.expense.iter().find(|n| n.name == "Fun").unwrap();
    let kids: Vec<&str> = fun.children.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(kids, ["Dining out", "Travel", "Gifts"]);
    assert_eq!(fun.cents, 2_000);
    // Pets goes to the top of the list at the top level.
    a.move_category("Pets", None, &names(&["Pets", "Food"]))
        .unwrap();
    let o = a.category_overview("2026-03-20", "month", None).unwrap();
    assert_eq!(o.expense[0].name, "Pets");
    // Pickers follow the order too.
    let choices = a.category_choices().unwrap();
    assert_eq!(choices[0], "Pets");
    // A parent with children can't go under another parent.
    assert!(a.move_category("Food", Some("Home"), &[]).is_err());
    // Renaming keeps its place.
    let mut a = a;
    a.rename_category("Pets", "Animals").unwrap();
    let o = a.category_overview("2026-03-20", "month", None).unwrap();
    assert_eq!(o.expense[0].name, "Animals");
}

#[test]
fn starter_income_categories_are_offered_as_income() {
    let a = App::in_memory().unwrap();
    let list = a.category_list().unwrap();
    let kind = |n: &str| list.iter().find(|c| c.name == n).map(|c| c.kind.clone());
    for n in [
        "Paycheck",
        "Salary",
        "Bonus",
        "Interest",
        "Dividends",
        "Other income",
        "Pay",
    ] {
        assert_eq!(kind(n).as_deref(), Some("income"), "{n}");
    }
    assert_eq!(kind("Mortgage").as_deref(), Some("expense"));
    let pay = list.iter().find(|c| c.name == "Pay").unwrap();
    assert!(pay.children.contains(&"Paycheck".to_string()));
    let choices = a.category_choices().unwrap();
    assert!(choices.contains(&"Paycheck".to_string()));
    assert!(choices.contains(&"Mortgage".to_string()));
}
