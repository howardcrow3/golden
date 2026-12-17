use fin_app::App;
use fin_core::NaiveDate;

fn app() -> App {
    App::in_memory()
        .unwrap()
        .with_clock(|| NaiveDate::from_ymd_opt(2026, 12, 9).unwrap())
}

#[test]
fn the_example_plan_lists_everything_as_assumed() {
    let a = app();
    let r = a.refine_plan().unwrap();
    assert!(r.example);
    assert_eq!(r.to_review, r.items.len());
    let keys: Vec<&str> = r.items.iter().map(|i| i.key.as_str()).collect();
    for k in [
        "assumption:real_return",
        "assumption:horizon_age",
        "assumption:ss_claim_age",
        "spending_rule",
        "withdrawal_order",
        "health",
        "medicare",
    ] {
        assert!(keys.contains(&k), "{k} missing from {keys:?}");
    }
    assert!(keys.iter().any(|k| k.starts_with("ss:")));
    let ret = r
        .items
        .iter()
        .find(|i| i.key == "assumption:real_return")
        .unwrap();
    assert!(ret.value.starts_with("Historical"), "{}", ret.value);
    assert_eq!(ret.pick_key.as_deref(), Some("real_return"));
    let health = r.items.iter().find(|i| i.key == "health").unwrap();
    assert!(health.value.starts_with("Not included"));
}

#[test]
fn keeping_and_picking_take_items_off_the_review_list() {
    let a = app();
    let before = a.refine_plan().unwrap().to_review;
    let r = a.keep_assumption("health").unwrap();
    assert_eq!(r.to_review, before - 1);
    assert_eq!(
        r.items.iter().find(|i| i.key == "health").unwrap().status,
        "kept"
    );
    // Picking an option makes it the person's own.
    a.set_pick("real_return", "Cautious").unwrap();
    let r = a.refine_plan().unwrap();
    let ret = r
        .items
        .iter()
        .find(|i| i.key == "assumption:real_return")
        .unwrap();
    assert_eq!(ret.status, "yours");
    assert!(ret.value.starts_with("Cautious"));
    // Assumed items come first.
    let first_other = r.items.iter().position(|i| i.status != "assumed").unwrap();
    assert!(r.items[first_other..].iter().all(|i| i.status != "assumed"));
}

#[test]
fn a_kept_value_comes_back_when_it_changes() {
    let a = app();
    a.keep_assumption("health").unwrap();
    let mut h = a.household().unwrap();
    h.health = true;
    h.spending_cents = 5_000_000; // a plan of their own, with money in it
    a.save_household(&h).unwrap();
    // Turned on by the person: theirs now.
    let r = a.refine_plan().unwrap();
    assert!(!r.example);
    assert_eq!(
        r.items.iter().find(|i| i.key == "health").unwrap().status,
        "yours"
    );
    // A saved household's ages and Social Security are the person's own entries.
    assert!(r
        .items
        .iter()
        .filter(|i| i.key.starts_with("ss:") || i.key.starts_with("retire:"))
        .all(|i| i.status == "yours"));
    // Keep Medicare as on, then turn it off and on again: it was kept at "Included", still is.
    a.keep_assumption("medicare").unwrap();
    assert_eq!(
        a.refine_plan()
            .unwrap()
            .items
            .iter()
            .find(|i| i.key == "medicare")
            .unwrap()
            .status,
        "kept"
    );
}

#[test]
fn keep_all_and_unknown_keys() {
    let a = app();
    let r = a.keep_all_assumptions().unwrap();
    assert_eq!(r.to_review, 0);
    assert!(a.keep_assumption("nope").is_err());
}

#[test]
fn kept_values_survive_a_backup() {
    let a = app();
    a.keep_assumption("withdrawal_order").unwrap();
    let text = a.backup_json().unwrap();
    let mut fresh = app();
    fresh.restore_backup(&text).unwrap();
    let r = fresh.refine_plan().unwrap();
    assert_eq!(
        r.items
            .iter()
            .find(|i| i.key == "withdrawal_order")
            .unwrap()
            .status,
        "kept"
    );
}

#[test]
fn lists_the_leftover_rule_and_the_needs_floor_for_guardrails() {
    let a = fin_app::App::in_memory()
        .unwrap()
        .with_clock(|| fin_core::NaiveDate::from_ymd_opt(2026, 12, 9).unwrap());
    let r = a.refine_plan().unwrap();
    let left = r.items.iter().find(|i| i.key == "leftover").unwrap();
    assert_eq!(left.value, "Invested in a taxable account");
    assert!(
        r.items.iter().all(|i| i.key != "needs"),
        "fixed spending has no floor"
    );
    let mut h = a.household().unwrap();
    h.spending_rule = "guardrails".into();
    a.save_household(&h).unwrap();
    let needs = a.refine_plan().unwrap();
    let n = needs.items.iter().find(|i| i.key == "needs").unwrap();
    assert_eq!(
        (n.value.as_str(), n.status.as_str()),
        ("No floor", "assumed")
    );
    h.needs_cents = Some(3_000_000);
    a.save_household(&h).unwrap();
    let r = a.refine_plan().unwrap();
    let n = r.items.iter().find(|i| i.key == "needs").unwrap();
    assert_eq!(
        (n.value.as_str(), n.status.as_str()),
        ("$30,000 a year (your needs)", "yours")
    );
}

#[test]
fn with_healthcare_on_lists_the_care_cost_against_the_state_median() {
    let a = fin_app::App::in_memory()
        .unwrap()
        .with_clock(|| fin_core::NaiveDate::from_ymd_opt(2026, 12, 9).unwrap());
    assert!(a
        .refine_plan()
        .unwrap()
        .items
        .iter()
        .all(|i| i.key != "ltc_cost"));
    let mut h = a.household().unwrap();
    h.health = true;
    h.state = "TX".into();
    a.save_household(&h).unwrap();
    let r = a.refine_plan().unwrap();
    let item = r.items.iter().find(|i| i.key == "ltc_cost").unwrap();
    assert_eq!(item.status, "assumed");
    assert!(item.value.contains("TX median"), "{}", item.value);
}
