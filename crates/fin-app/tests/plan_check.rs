use fin_app::household::Household;
use fin_app::App;
use fin_core::NaiveDate;

fn app() -> App {
    App::in_memory()
        .unwrap()
        .with_clock(|| NaiveDate::from_ymd_opt(2026, 12, 9).unwrap())
}

fn keys(a: &App) -> Vec<String> {
    a.plan_check()
        .unwrap()
        .gaps
        .into_iter()
        .map(|g| g.key)
        .collect()
}

#[test]
fn the_example_plan_is_not_complete() {
    let a = app();
    let c = a.plan_check().unwrap();
    assert!(!c.complete);
    assert_eq!(c.gaps[0].key, "household");
    assert_eq!(c.gaps[0].page, "Retirement");
    assert!(c.summary.starts_with("Not yet:"), "{}", c.summary);
}

#[test]
fn missing_social_security_income_and_health_are_flagged() {
    let a = app();
    let mut h = Household::sample();
    h.people[0].ss_annual_cents = 0;
    h.streams.clear();
    a.save_household(&h).unwrap();
    let k = keys(&a);
    assert!(k.contains(&"social_security".to_string()), "{k:?}");
    assert!(k.contains(&"income".to_string()), "{k:?}");
    assert!(k.contains(&"health".to_string()), "{k:?}");
    assert!(!k.contains(&"household".to_string()));
    // High-weight gaps come first.
    let c = a.plan_check().unwrap();
    let first_normal = c.gaps.iter().position(|g| g.weight == "normal").unwrap();
    assert!(c.gaps[first_normal..].iter().all(|g| g.weight == "normal"));
}

#[test]
fn spending_far_from_the_books_is_flagged() {
    let mut a = app();
    let mut h = Household::sample();
    h.spending_cents = 9_000_000; // $90,000 a year in the plan
    a.save_household(&h).unwrap();
    let mut csv = String::from("Date,Description,Amount\n");
    for m in 6..=11 {
        csv += &format!("{m:02}/03/2026,CORNER GROCER,-2000.00\n"); // $24,000 a year
    }
    a.import_statement(csv.as_bytes(), "Checking", "checking")
        .unwrap();
    let c = a.plan_check().unwrap();
    let g = c.gaps.iter().find(|g| g.key == "spending_match").unwrap();
    assert!(g.detail.contains("$90,000"), "{}", g.detail);
    assert!(g.detail.contains("$24,000"), "{}", g.detail);
    assert_eq!(g.field.as_deref(), Some("Spending per year"));
    // Use the books' figure and it goes away.
    a.use_books_spending().unwrap();
    assert!(!keys(&a).contains(&"spending_match".to_string()));
}

#[test]
fn a_mortgage_in_the_books_without_a_home_in_the_plan() {
    let mut a = app();
    a.save_household(&Household::sample()).unwrap();
    a.import_statement(
        b"Date,Description,Amount\n11/01/2026,ROCKET MORTGAGE,-2100.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let id = a.transactions("2026-11-01", "2026-11-30", false).unwrap()[0].id;
    a.set_category(id, "Mortgage", false).unwrap();
    assert!(keys(&a).contains(&"home".to_string()));
}

#[test]
fn a_filled_in_plan_is_complete() {
    let a = app();
    let mut h = Household::sample();
    h.health = true;
    a.save_household(&h).unwrap();
    a.keep_all_assumptions().unwrap();
    let c = a.plan_check().unwrap();
    assert!(c.complete, "{:?}", c.gaps);
    assert!(c.summary.starts_with("Your plan looks complete"));
    assert!(c.looks_good.contains(&"Healthcare costs".to_string()));
}

#[test]
fn ask_answers_is_my_plan_complete() {
    let a = app();
    for q in [
        "Is my plan complete?",
        "what's missing from my plan",
        "What am I missing?",
    ] {
        let ans = a.ask(q).unwrap();
        assert!(ans.understood, "{q}");
        assert!(ans.text.starts_with("Not yet:"), "{q}: {}", ans.text);
        assert!(ans.text.contains("• Your household:"), "{}", ans.text);
    }
    // Other questions still go to the money answers.
    assert!(!a
        .ask("How much did I spend last month?")
        .unwrap()
        .text
        .starts_with("Not yet"));
}
