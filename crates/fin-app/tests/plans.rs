//! Base plan and alternate plans: an alternate keeps only its differences, Base edits reach it,
//! and saved what-if scenarios keep working as alternates.
use fin_app::chat::Change;
use fin_app::goals::Goal;
use fin_app::household::{EventRow, Household};
use fin_app::App;
use fin_core::NaiveDate;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 16).unwrap()
}

/// An app with a saved household: two people, a job each and one planned event.
fn app() -> App {
    let a = App::in_memory()
        .unwrap()
        .with_clock(today)
        .with_sample_household();
    let mut h = Household::sample();
    h.events.push(EventRow {
        id: String::new(),
        label: "New roof".into(),
        year: 2030,
        cents: 2_000_000,
        off: false,
        pay_from: None,
    });
    a.save_household(&h).unwrap();
    a
}

#[test]
fn every_item_gets_a_lasting_id() {
    let a = app();
    let h = a.household().unwrap();
    assert!(h.streams.iter().all(|s| s.id.len() == 12));
    assert!(h.events.iter().all(|e| e.id.len() == 12));
    let ids: Vec<_> = h.streams.iter().map(|s| s.id.clone()).collect();
    // Saving again keeps them.
    a.save_household(&h).unwrap();
    let again: Vec<_> = a
        .household()
        .unwrap()
        .streams
        .iter()
        .map(|s| s.id.clone())
        .collect();
    assert_eq!(ids, again);
}

#[test]
fn a_new_plan_is_the_base_plan_until_changed() {
    let a = app();
    let p = a.new_plan("Retire at 60").unwrap();
    assert_eq!(a.household_for(Some(p.id)).unwrap(), a.household().unwrap());
    assert_eq!(p.updated, "2026-11-16");
    assert!(a.new_plan("retire at 60").is_err(), "names are unique");
    assert!(a.new_plan(" ").is_err());
}

#[test]
fn an_alternate_changes_only_itself() {
    let a = app();
    let p = a.new_plan("Retire at 60").unwrap();
    let mut h = a.household_for(Some(p.id)).unwrap();
    h.people[0].retire_age = 60;
    h.events.clear();
    a.save_household_in(Some(p.id), &h).unwrap();

    let base = a.household().unwrap();
    assert_ne!(base.people[0].retire_age, 60, "Base plan untouched");
    assert_eq!(base.events.len(), 1);
    let alt = a.household_for(Some(p.id)).unwrap();
    assert_eq!(alt.people[0].retire_age, 60);
    assert!(alt.events.is_empty(), "the roof is left out of this plan");
}

#[test]
fn base_edits_reach_alternates_except_what_they_changed() {
    let a = app();
    let p = a.new_plan("Retire at 60").unwrap();
    let mut h = a.household_for(Some(p.id)).unwrap();
    h.people[0].retire_age = 60;
    a.save_household_in(Some(p.id), &h).unwrap();

    let mut base = a.household().unwrap();
    base.people[0].retire_age = 67;
    base.streams[0].annual_cents += 1_000_000;
    base.spending_cents = 7_000_000;
    a.save_household(&base).unwrap();

    let alt = a.household_for(Some(p.id)).unwrap();
    assert_eq!(alt.people[0].retire_age, 60, "its own retirement age stays");
    assert_eq!(alt.streams[0].annual_cents, base.streams[0].annual_cents);
    assert_eq!(alt.spending_cents, 7_000_000);
}

#[test]
fn items_only_in_one_plan() {
    let a = app();
    let p = a.new_plan("Sell the house").unwrap();
    let mut h = a.household_for(Some(p.id)).unwrap();
    h.events.push(EventRow {
        id: String::new(),
        label: "House sale".into(),
        year: 2031,
        cents: -40_000_000,
        off: false,
        pay_from: None,
    });
    a.save_household_in(Some(p.id), &h).unwrap();
    let alt = a.household_for(Some(p.id)).unwrap();
    assert_eq!(alt.events.len(), 2);
    assert!(alt.events.iter().all(|e| !e.id.is_empty()));
    assert_eq!(a.household().unwrap().events.len(), 1);
    // Editing the added item later changes it in place, not as a second copy.
    let mut h = alt.clone();
    h.events[1].year = 2032;
    a.save_household_in(Some(p.id), &h).unwrap();
    let alt = a.household_for(Some(p.id)).unwrap();
    assert_eq!(alt.events.len(), 2);
    assert_eq!(alt.events[1].year, 2032);
}

#[test]
fn a_saved_what_if_becomes_an_alternate_with_the_same_numbers() {
    let a = app();
    let s = a
        .save_scenario(
            "Retire at 62",
            &[Change::RetireAt { person: 0, age: 62 }],
            today(),
        )
        .unwrap();
    let alt = a.household_for(Some(s.id)).unwrap();
    assert_eq!(alt.people[0].retire_age, 62);
    // Editing it as a plan folds the what-if into its differences without applying it twice.
    let mut h = alt.clone();
    h.spending_cents = 6_000_000;
    a.save_household_in(Some(s.id), &h).unwrap();
    let again = a.household_for(Some(s.id)).unwrap();
    assert_eq!(again.people[0].retire_age, 62);
    assert_eq!(again.spending_cents, 6_000_000);
    let saved = a
        .list_scenarios()
        .unwrap()
        .into_iter()
        .find(|x| x.id == s.id)
        .unwrap();
    assert!(saved.changes.is_empty());
}

#[test]
fn a_bad_alternate_is_refused() {
    let a = app();
    let p = a.new_plan("Too early").unwrap();
    let mut h = a.household_for(Some(p.id)).unwrap();
    h.people[0].retire_age = 200;
    assert!(a.save_household_in(Some(p.id), &h).is_err());
    assert_eq!(a.household_for(Some(p.id)).unwrap(), a.household().unwrap());
}

#[test]
fn the_viewed_plan_is_remembered_and_falls_back_to_base() {
    let a = app();
    assert_eq!(a.active_plan().unwrap(), None);
    let p = a.new_plan("Alt").unwrap();
    a.set_active_plan(Some(p.id)).unwrap();
    assert_eq!(a.active_plan().unwrap(), Some(p.id));
    assert!(a.set_active_plan(Some(99)).is_err());
    a.delete_scenario(p.id).unwrap();
    assert_eq!(a.active_plan().unwrap(), None);
}

#[test]
fn goals_can_differ_by_plan() {
    let a = app();
    let goal = |name: &str, target: i64| Goal {
        id: String::new(),
        name: name.into(),
        target_cents: target,
        saved_cents: 0,
        by_date: "2030-01-01".into(),
        ..Default::default()
    };
    a.set_goal(goal("Car", 3_000_000)).unwrap();
    a.set_goal(goal("Boat", 5_000_000)).unwrap();
    let p = a.new_plan("No boat").unwrap();
    let mut g = a.plan_setting(Some(p.id), "goals").unwrap().unwrap();
    g.as_array_mut().unwrap().retain(|x| x["name"] != "Boat");
    a.save_plan_setting(p.id, "goals", &g).unwrap();
    let alt = a.plan_setting(Some(p.id), "goals").unwrap().unwrap();
    assert_eq!(alt.as_array().unwrap().len(), 1);
    let base = a.plan_setting(None, "goals").unwrap().unwrap();
    assert_eq!(base.as_array().unwrap().len(), 2);
    // Settings that aren't per plan can't be saved per plan.
    assert!(a
        .save_plan_setting(p.id, "budgets", &serde_json::json!({}))
        .is_err());
}

#[test]
fn goals_screen_follows_the_viewed_plan() {
    let a = app();
    let goal = |name: &str, target: i64| Goal {
        id: String::new(),
        name: name.into(),
        target_cents: target,
        saved_cents: 0,
        by_date: "2030-01-01".into(),
        ..Default::default()
    };
    a.set_goal(goal("Car", 3_000_000)).unwrap();
    a.set_goal(goal("Boat", 5_000_000)).unwrap();
    let ids: Vec<String> = a.goals().unwrap().iter().map(|g| g.id.clone()).collect();
    assert!(ids.iter().all(|id| id.len() == 12));
    let p = a.new_plan("Bigger car, no boat").unwrap();
    a.set_active_plan(Some(p.id)).unwrap();
    assert_eq!(a.viewed_plan().unwrap().name, "Bigger car, no boat");

    // Edits while viewing the alternate change only the alternate.
    a.set_goal(goal("Car", 4_500_000)).unwrap();
    a.remove_goal("Boat").unwrap();
    a.set_goal(goal("Cabin", 9_000_000)).unwrap();
    let alt = a.goals().unwrap();
    let names: Vec<_> = alt.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names.len(), 2);
    assert!(names.contains(&"Car") && names.contains(&"Cabin"));
    let car = alt.iter().find(|g| g.name == "Car").unwrap();
    assert_eq!(car.target_cents, 4_500_000);
    assert!(ids.contains(&car.id), "the car keeps its Base id");
    let states = a.item_states(p.id, "goals", "").unwrap();
    assert_eq!(states.get(&car.id).map(String::as_str), Some("changed"));
    let cabin = alt.iter().find(|g| g.name == "Cabin").unwrap();
    assert_eq!(states.get(&cabin.id).map(String::as_str), Some("added"));

    // The Base plan keeps its own goals.
    a.set_active_plan(None).unwrap();
    assert_eq!(a.viewed_plan().unwrap().id, None);
    let base = a.goals().unwrap();
    assert_eq!(base.len(), 2);
    assert_eq!(
        base.iter().find(|g| g.name == "Car").unwrap().target_cents,
        3_000_000
    );
    assert!(base.iter().any(|g| g.name == "Boat"));
    // A Base edit to a goal the alternate didn't touch still reaches it: none left untouched
    // here, so a new Base goal shows up in the alternate.
    a.set_goal(goal("Roof", 2_000_000)).unwrap();
    a.set_active_plan(Some(p.id)).unwrap();
    assert!(a.goals().unwrap().iter().any(|g| g.name == "Roof"));
}

#[test]
fn an_alternate_item_can_become_the_base_one() {
    let a = app();
    let p = a.new_plan("Pricier roof").unwrap();
    let q = a.new_plan("Other").unwrap();
    let mut h = a.household_for(Some(p.id)).unwrap();
    let roof = h.events.iter().position(|e| e.label == "New roof").unwrap();
    let id = h.events[roof].id.clone();
    h.events[roof].cents = 3_000_000;
    h.events.push(EventRow {
        id: String::new(),
        label: "Boat".into(),
        year: 2031,
        cents: 4_000_000,
        off: false,
        pay_from: None,
    });
    a.save_household_in(Some(p.id), &h).unwrap();
    let states = a.item_states(p.id, "household", "events").unwrap();
    assert_eq!(states.get(&id).map(String::as_str), Some("changed"));
    let boat = states
        .iter()
        .find(|(_, v)| v.as_str() == "added")
        .unwrap()
        .0
        .clone();

    a.use_in_base(p.id, "household", "events", &id).unwrap();
    a.use_in_base(p.id, "household", "events", &boat).unwrap();
    let base = a.household().unwrap();
    assert_eq!(
        base.events.iter().find(|e| e.id == id).unwrap().cents,
        3_000_000
    );
    assert!(base
        .events
        .iter()
        .any(|e| e.id == boat && e.label == "Boat"));
    // The alternate no longer differs, and the other alternate gets both.
    assert!(a
        .item_states(p.id, "household", "events")
        .unwrap()
        .is_empty());
    let other = a.household_for(Some(q.id)).unwrap();
    assert_eq!(
        other.events.iter().find(|e| e.id == id).unwrap().cents,
        3_000_000
    );
    assert!(other.events.iter().any(|e| e.id == boat));
    assert!(a.use_in_base(p.id, "household", "events", "nope").is_err());
}

#[test]
fn compare_and_make_plan_use_the_alternate() {
    let a = app();
    let p = a.new_plan("Retire at 60").unwrap();
    let mut h = a.household_for(Some(p.id)).unwrap();
    h.people[0].retire_age = 60;
    a.save_household_in(Some(p.id), &h).unwrap();
    a.make_plan(p.id).unwrap();
    assert_eq!(a.household().unwrap().people[0].retire_age, 60);
    a.undo_make_plan().unwrap();
    assert_ne!(a.household().unwrap().people[0].retire_age, 60);
}

#[test]
fn projections_picks_and_kept_what_ifs_follow_the_viewed_plan() {
    let a = app();
    let p = a.new_plan("Retire at 60").unwrap();
    let mut h = a.household_for(Some(p.id)).unwrap();
    h.people[0].retire_age = 60;
    a.save_household_in(Some(p.id), &h).unwrap();

    let base_plan = format!("{:?}", a.plan(today()).unwrap().0);
    a.set_active_plan(Some(p.id)).unwrap();
    assert_eq!(a.viewed_household().unwrap().people[0].retire_age, 60);
    assert_ne!(
        format!("{:?}", a.plan(today()).unwrap().0),
        base_plan,
        "projections run on the alternate"
    );

    // An assumption pick while viewing the alternate stays in it.
    let row = a.assumptions().unwrap().into_iter().next().unwrap();
    let other = row
        .options
        .iter()
        .find(|o| o.label != row.active)
        .unwrap()
        .label
        .clone();
    a.set_pick(&row.key, &other).unwrap();
    assert_eq!(
        a.viewed_household().unwrap().picks.get(&row.key),
        Some(&other)
    );
    assert!(!a.household().unwrap().picks.contains_key(&row.key));

    // Keeping a what-if while viewing the alternate changes only the alternate.
    a.apply_changes(&[Change::Spending { cents: 5_500_000 }])
        .unwrap();
    assert_eq!(a.viewed_household().unwrap().spending_cents, 5_500_000);
    assert_ne!(a.household().unwrap().spending_cents, 5_500_000);

    // Back on Base, everything reads as before.
    a.set_active_plan(None).unwrap();
    assert_eq!(format!("{:?}", a.plan(today()).unwrap().0), base_plan);
}

#[test]
fn plan_cards_score_base_and_each_alternate() {
    let a = app();
    let p = a.new_plan("Retire at 55").unwrap();
    let mut h = a.household_for(Some(p.id)).unwrap();
    h.people[0].retire_age = 55;
    a.save_household_in(Some(p.id), &h).unwrap();
    a.set_active_plan(Some(p.id)).unwrap();
    let cards = a.prepare_plan_cards(today()).unwrap().run(200);
    assert_eq!(cards.len(), 2);
    assert_eq!(cards[0].id, None);
    assert_eq!(cards[0].name, "Base plan");
    assert!(!cards[0].viewing);
    assert_eq!(cards[1].id, Some(p.id));
    assert!(cards[1].viewing);
    assert_eq!(cards[1].updated, "2026-11-16");
    let base = cards[0].success_rate.unwrap();
    let early = cards[1].success_rate.unwrap();
    assert!((0.0..=1.0).contains(&base));
    assert!(early <= base, "retiring ten years early can't do better");
}

#[test]
fn choose_which_alternates_have_a_base_item() {
    let a = app();
    let p1 = a.new_plan("Stay").unwrap();
    let p2 = a.new_plan("Move").unwrap();
    let roof = a.household().unwrap().events[0].id.clone();
    let all = a.item_plans("household", "events", &roof).unwrap();
    assert!(all.iter().all(|x| x.included && !x.changed));
    let after = a
        .set_item_plans("household", "events", &roof, &[p1.id])
        .unwrap();
    assert!(after.iter().find(|x| x.plan == p1.id).unwrap().included);
    assert!(!after.iter().find(|x| x.plan == p2.id).unwrap().included);
    assert_eq!(a.household_for(Some(p1.id)).unwrap().events.len(), 1);
    assert!(a.household_for(Some(p2.id)).unwrap().events.is_empty());
    assert_eq!(a.household().unwrap().events.len(), 1, "Base keeps it");
    // Back in every plan, with no leftovers.
    a.set_item_plans("household", "events", &roof, &[p1.id, p2.id])
        .unwrap();
    let s = a.list_scenarios().unwrap();
    assert!(s.iter().all(|x| x.diffs.is_empty()));
    assert!(a.item_plans("budgets", "", "x").is_err());
}

#[test]
fn the_viewed_alternate_says_which_items_are_its_own() {
    let a = app();
    let p = a.new_plan("Alt").unwrap();
    let mut h = a.household_for(Some(p.id)).unwrap();
    h.streams[0].annual_cents += 100;
    h.events.push(EventRow {
        id: String::new(),
        label: "Boat".into(),
        year: 2031,
        cents: 100,
        off: false,
        pay_from: None,
    });
    a.save_household_in(Some(p.id), &h).unwrap();
    let alt = a.household_for(Some(p.id)).unwrap();
    let streams = a.item_states(p.id, "household", "streams").unwrap();
    assert_eq!(
        streams.get(&alt.streams[0].id).map(String::as_str),
        Some("changed")
    );
    let events = a.item_states(p.id, "household", "events").unwrap();
    assert_eq!(
        events.get(&alt.events[1].id).map(String::as_str),
        Some("added")
    );
    assert!(!events.contains_key(&alt.events[0].id));
}

#[test]
fn compare_says_how_each_alternate_differs_from_base() {
    let a = app();
    let p = a.new_plan("Retire at 60").unwrap();
    let mut h = a.household_for(Some(p.id)).unwrap();
    h.people[0].retire_age = 60;
    h.events.clear();
    h.spending_cents += 1_000_000;
    a.save_household_in(Some(p.id), &h).unwrap();
    let reply = a
        .prepare_compare(&[p.id], today())
        .unwrap()
        .run(100)
        .unwrap();
    assert_eq!(reply.columns[0].name, "Base plan");
    let words = reply.columns[1].descriptions.join(" | ");
    assert!(words.contains("retire at 60"), "{words}");
    assert!(words.contains("Spending"), "{words}");
    assert!(
        words.contains("Leaves out event New roof (2030)"),
        "{words}"
    );
    // A plain saved what-if keeps its own wording.
    let s = a
        .save_scenario(
            "Retire at 62",
            &[Change::RetireAt { person: 0, age: 62 }],
            today(),
        )
        .unwrap();
    let reply = a
        .prepare_compare(&[s.id], today())
        .unwrap()
        .run(100)
        .unwrap();
    assert_eq!(reply.columns[1].descriptions, s.descriptions);
}

#[test]
fn budget_plan_cells_can_differ_by_plan() {
    use serde_json::json;
    let a = app();
    let p = a.new_plan("Lean year").unwrap();
    // No budget plan saved yet: an alternate can still keep its own.
    let mine = json!({"months": {"Dining": {"2027-01": 20000}}, "income": {}});
    a.save_plan_setting(p.id, "budget.plan", &mine).unwrap();
    assert_eq!(
        a.plan_setting(Some(p.id), "budget.plan").unwrap(),
        Some(mine)
    );
    assert_eq!(a.plan_setting(None, "budget.plan").unwrap(), None);
}

#[test]
fn a_birth_date_typed_in_an_alternate_reaches_every_plan() {
    let a = app();
    let p = a.new_plan("Retire at 60").unwrap();
    a.set_active_plan(Some(p.id)).unwrap();
    let mut h = a.viewed_household().unwrap();
    h.people[0].birth_date = "1970-02-28".into();
    h.people[0].retire_age = 60;
    a.save_viewed_household(&h).unwrap();

    assert_eq!(
        a.household().unwrap().people[0].birth_date,
        "1970-02-28",
        "Base has it"
    );
    assert_ne!(
        a.household().unwrap().people[0].retire_age,
        60,
        "plan choices stay in the plan"
    );
    let alt = a.household_for(Some(p.id)).unwrap();
    assert_eq!(alt.people[0].birth_date, "1970-02-28");
    assert_eq!(alt.people[0].retire_age, 60);
    // A later Base change reaches the alternate too: it holds no birth date of its own.
    let mut base = a.household().unwrap();
    base.people[0].birth_date = "1971-03-01".into();
    a.save_household(&base).unwrap();
    assert_eq!(
        a.household_for(Some(p.id)).unwrap().people[0].birth_date,
        "1971-03-01"
    );
}

#[test]
fn an_old_copy_never_puts_back_an_older_birth_date() {
    let a = app();
    // A screen (Retirement) reads the household and is left open.
    let stale = a.household().unwrap();
    // Meanwhile the birth date is typed in Settings > Family.
    let mut fam = a.household().unwrap();
    fam.people[0].birth_date = "1972-07-04".into();
    a.save_household_edit(&fam, Some(&stale)).unwrap();
    // The open screen saves its own change from its older copy.
    let mut edited = stale.clone();
    edited.spending_cents = 5_500_000;
    a.save_household_edit(&edited, Some(&stale)).unwrap();

    let now = a.household().unwrap();
    assert_eq!(
        now.people[0].birth_date, "1972-07-04",
        "the typed birth date stays"
    );
    assert_eq!(
        now.spending_cents, 5_500_000,
        "the other screen's change is saved too"
    );
    assert_eq!(
        now.streams.len(),
        stale.streams.len(),
        "no item doubled or lost"
    );
}

#[test]
fn a_merged_save_keeps_added_and_removed_items() {
    let a = app();
    let loaded = a.household().unwrap();
    let mut other = loaded.clone();
    other.spending_cents = 4_000_000;
    a.save_household(&other).unwrap();

    let mut edited = loaded.clone();
    edited.events.clear();
    edited.children.push(fin_app::household::ChildRow {
        name: "Kim".into(),
        birth_year: 2015,
        ..Default::default()
    });
    a.save_household_edit(&edited, Some(&loaded)).unwrap();
    let now = a.household().unwrap();
    assert!(now.events.is_empty());
    assert_eq!(now.children.iter().filter(|c| c.name == "Kim").count(), 1);
    assert_eq!(now.spending_cents, 4_000_000);
}

#[test]
fn birth_dates_saved_in_alternates_before_the_fix_move_to_base() {
    let a = app();
    let p = a.new_plan("Retire at 60").unwrap();
    // How 0.8.0 stored a birth date typed while viewing an alternate.
    let mut list = a.list_scenarios().unwrap();
    let id = a.household().unwrap().people[0].id.clone();
    let diff: fin_app::overlay::SettingDiff = serde_json::from_value(serde_json::json!({
        "lists": {"people": [[id, {"kind": "changed", "patch": {"birthDate": "1969-12-01", "retireAge": 60}}]]}
    }))
    .unwrap();
    list.iter_mut()
        .find(|s| s.id == p.id)
        .unwrap()
        .diffs
        .insert("household".into(), diff);
    a.db()
        .set_setting("scenarios", &serde_json::to_string(&list).unwrap())
        .unwrap();
    let _ = a.db().delete_setting("plans.birth_dates_shared");

    assert_eq!(a.household().unwrap().people[0].birth_date, "1969-12-01");
    let alt = a.household_for(Some(p.id)).unwrap();
    assert_eq!(alt.people[0].birth_date, "1969-12-01");
    assert_eq!(alt.people[0].retire_age, 60, "the plan's own choice stays");
}
