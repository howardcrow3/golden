use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

/// Two months of eating out under two names, and a grocery run the built-in rules file.
fn app() -> App {
    let mut a = App::in_memory().unwrap().with_clock(|| d(2026, 3, 1));
    let csv = "Date,Description,Amount\n\
               01/05/2026,TACO PLACE,-20.00\n\
               01/09/2026,NOODLE BAR,-30.00\n\
               02/05/2026,TACO PLACE,-25.00\n\
               02/07/2026,WHOLE FOODS MARKET,-80.00\n";
    a.import_statement(csv.as_bytes(), "Checking", "checking")
        .unwrap();
    let rows = a.transactions("2026-01-01", "2026-12-31", false).unwrap();
    let id = |p: &str| rows.iter().find(|r| r.payee == p).unwrap().id;
    a.set_category(id("TACO PLACE"), "Dining", true).unwrap();
    a.set_category(id("NOODLE BAR"), "Restaurants", true)
        .unwrap();
    a.set_budget("Dining", 10_000).unwrap();
    a.set_budget("Restaurants", 5_000).unwrap();
    a
}

fn cats(a: &App) -> Vec<(String, String)> {
    a.transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .into_iter()
        .map(|r| (r.payee, r.category.unwrap_or_default()))
        .collect()
}

#[test]
fn merging_moves_lines_and_budgets_and_asks_about_rules() {
    let mut a = app();
    let r = a.merge_category("Restaurants", "Dining", false).unwrap();
    assert_eq!((r.moved, r.rules_rewritten), (1, 0));
    assert!(cats(&a).contains(&("NOODLE BAR".into(), "Dining".into())));
    assert_eq!(a.budgets().unwrap().monthly.get("Dining"), Some(&15_000));
    assert!(!a.budgets().unwrap().monthly.contains_key("Restaurants"));
    let list = a.category_list().unwrap();
    // The remembered rule still names it, so it stays listed with nothing in it.
    assert!(list.iter().any(|c| c.name == "Restaurants" && c.lines == 0));
    // The remembered rule was left alone, so a new noodle bar line brings the name back.
    a.import_statement(
        b"Date,Description,Amount\n03/01/2026,NOODLE BAR,-12.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    assert!(cats(&a).contains(&("NOODLE BAR".into(), "Restaurants".into())));
}

#[test]
fn merging_with_rules_rewritten_files_new_lines_in_the_kept_category() {
    let mut a = app();
    let r = a.merge_category("Restaurants", "Dining", true).unwrap();
    assert_eq!(r.rules_rewritten, 1);
    a.import_statement(
        b"Date,Description,Amount\n03/01/2026,NOODLE BAR,-12.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    assert!(!cats(&a).iter().any(|(_, c)| c == "Restaurants"));
}

#[test]
fn renaming_follows_everywhere_including_built_in_rules_after_a_restart() {
    let mut a = app();
    a.rename_category("Groceries", "Food").unwrap();
    assert!(cats(&a).contains(&("WHOLE FOODS MARKET".into(), "Food".into())));
    a.rename_category("Dining", "Eating out").unwrap();
    assert_eq!(
        a.budgets().unwrap().monthly.get("Eating out"),
        Some(&10_000)
    );
    assert!(
        a.rename_category("Eating out", "Restaurants").is_err(),
        "taken: merge instead"
    );
    assert!(a.rename_category("Transfer", "Moves").is_err());
    // A backup restored or the app reopened rebuilds the built-in rules: the alias still holds.
    a.import_statement(
        b"Date,Description,Amount\n03/02/2026,WHOLE FOODS #2,-40.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    assert!(cats(&a).contains(&("WHOLE FOODS #2".into(), "Food".into())));
    assert!(!a
        .category_choices()
        .unwrap()
        .contains(&"Groceries".to_string()));
}

#[test]
fn adding_hiding_and_grouping() {
    let a = app();
    a.add_category("Pets", "expense", Some("Home")).unwrap();
    let pets = a
        .category_list()
        .unwrap()
        .into_iter()
        .find(|c| c.name == "Pets")
        .unwrap();
    assert_eq!((pets.lines, pets.group.as_deref()), (0, Some("Home")));
    assert!(a.category_choices().unwrap().contains(&"Pets".to_string()));
    a.set_category_hidden("Pets", true).unwrap();
    assert!(!a.category_choices().unwrap().contains(&"Pets".to_string()));
    assert!(a
        .category_list()
        .unwrap()
        .iter()
        .any(|c| c.name == "Pets" && c.hidden));
    a.set_category_hidden("Pets", false).unwrap();
    assert!(a.category_choices().unwrap().contains(&"Pets".to_string()));
    assert!(a.set_category_hidden("Transfer", true).is_err());
    assert!(a.add_category(" ", "expense", None).is_err());
}
