use fin_app::household::{Household, PersonRow, StreamRow};
use fin_app::App;
use fin_core::NaiveDate;
use fin_plan::quickplan;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn app() -> App {
    App::in_memory()
        .unwrap()
        .with_clock(|| d(2026, 11, 16))
        .with_sample_household()
}

const TODAY: fn() -> NaiveDate = || d(2026, 11, 16);

fn run(app: &App) -> quickplan::QuickPlanResult {
    let (plan, picks) = app.plan(TODAY()).unwrap();
    quickplan::run_plan(&plan, &picks, 300).unwrap()
}

fn second_person() -> PersonRow {
    PersonRow {
        id: String::new(),
        name: "Sam".into(),
        birth_date: "1983-02-10".into(),
        retire_age: 60,
        ss_annual_cents: 2_400_000,
        ..Default::default()
    }
}

#[test]
fn first_run_shows_an_editable_sample_and_saves_changes() {
    let app = App::in_memory().unwrap().with_clock(|| d(2026, 11, 16));
    // A new user starts with no money at all: nothing invented is ever shown as theirs.
    let start = app.household().unwrap();
    assert_eq!(start, Household::starter());
    assert!(!start.has_money());
    assert!(app.plan_needs_setup().unwrap());
    let mut h = app.household().unwrap();
    h.state = "ca".into();
    h.spending_cents = 7_000_000;
    app.save_household(&h).unwrap();
    let got = app.household().unwrap();
    assert_eq!(got.state, "CA");
    assert_eq!(got.spending_cents, 7_000_000);
    assert!(!app.plan_needs_setup().unwrap());
}

#[test]
fn age_comes_from_the_birth_date_including_before_the_birthday() {
    let h = Household::sample(); // 1981-06-15
    assert_eq!(h.age_on(d(2026, 6, 14)).unwrap(), 44);
    assert_eq!(h.age_on(d(2026, 6, 15)).unwrap(), 45);
    let mut bad = h.clone();
    bad.people[0].birth_date = "June 1981".into();
    assert!(bad.age_on(d(2026, 1, 1)).is_err());
}

#[test]
fn bad_profiles_are_refused_with_a_reason() {
    let app = app();
    let base = app.household().unwrap();
    let mut cases = vec![];
    let mut c = base.clone();
    c.people[0].retire_age = 40;
    cases.push(("retirement age", c));
    let mut c = base.clone();
    c.state = "Texas".into();
    cases.push(("two-letter", c));
    let mut c = base.clone();
    c.spending_cents = -1;
    cases.push(("negative", c));
    let mut c = base.clone();
    c.people[0].birth_date = "2020-01-01".into();
    cases.push(("between 18 and 100", c));
    let mut c = base.clone();
    c.streams[0].person = 3;
    cases.push(("which person", c));
    let mut c = base.clone();
    c.streams[0].start_year = Some(2030);
    c.streams[0].end_year = Some(2028);
    cases.push(("before the first year", c));
    let mut c = base.clone();
    c.people.clear();
    cases.push(("between one and four", c));
    for (needle, c) in cases {
        let err = app.save_household(&c).unwrap_err();
        assert!(err.contains(needle), "{needle}: {err}");
    }
    assert_eq!(app.household().unwrap(), base);
}

#[test]
fn assumptions_list_options_with_probabilities_and_the_active_one() {
    let app = app();
    let rows = app.assumptions().unwrap();
    let ret = rows.iter().find(|r| r.key == "real_return").unwrap();
    assert_eq!(ret.options.len(), 3);
    assert_eq!(ret.active, "Historical");
    assert!(!ret.picked);
    let total: f64 = ret.options.iter().map(|o| o.probability).sum();
    assert!((total - 1.0).abs() < 1e-9);

    app.set_pick("real_return", "Cautious").unwrap();
    let ret = app
        .assumptions()
        .unwrap()
        .into_iter()
        .find(|r| r.key == "real_return")
        .unwrap();
    assert_eq!((ret.active.as_str(), ret.picked), ("Cautious", true));
    app.set_pick("real_return", "").unwrap();
    assert!(
        !app.assumptions()
            .unwrap()
            .iter()
            .find(|r| r.key == "real_return")
            .unwrap()
            .picked
    );
    assert!(app.set_pick("real_return", "Moonshot").is_err());
    assert!(app.set_pick("nonsense", "Flat").is_err());
}

#[test]
fn saved_household_drives_the_plan_and_a_cautious_pick_lowers_success() {
    let app = app();
    let base = run(&app);
    assert_eq!(base.years[0].age, 45);
    assert!(base.success_rate > 0.0 && base.success_rate <= 1.0);
    app.set_pick("real_return", "Cautious").unwrap();
    let cautious = run(&app);
    assert!(cautious.success_rate <= base.success_rate);
    assert!((cautious.real_return - 0.02).abs() < 1e-9);

    let mut h = app.household().unwrap();
    h.spending_cents *= 3;
    app.save_household(&h).unwrap();
    assert!(run(&app).success_rate < cautious.success_rate);
}

#[test]
fn a_second_person_and_their_income_help_the_plan() {
    let app = app();
    let mut h = app.household().unwrap();
    h.spending_cents = 12_000_000;
    app.save_household(&h).unwrap();
    let alone = run(&app);

    h.people.push(second_person());
    h.streams.push(StreamRow {
        id: String::new(),
        self_employed: false,
        kind: None,
        employer_match_cents: 0,
        hsa_cents: 0,
        label: "Sam salary".into(),
        person: 1,
        annual_cents: 9_000_000,
        start_year: None,
        end_year: None,
        contribution_cents: 1_000_000,
        ..Default::default()
    });
    app.save_household(&h).unwrap();
    let (plan, _) = app.plan(TODAY()).unwrap();
    assert_eq!(plan.people.len(), 2);
    assert_eq!(plan.social_security.len(), 2);
    let sam = plan
        .streams
        .iter()
        .find(|s| s.label == "Sam salary")
        .unwrap();
    // Sam is 43, retires at 60: last working year is 2026 + 17 - 1.
    assert_eq!((sam.start_year, sam.end_year), (2026, 2042));
    assert!(run(&app).success_rate >= alone.success_rate);
}

#[test]
fn lumpy_income_is_a_one_time_stream_in_its_own_year() {
    let app = app();
    let mut h = app.household().unwrap();
    let without = {
        h.spending_cents = 4_000_000;
        h.streams[0].annual_cents = 0;
        app.save_household(&h).unwrap();
        run(&app)
    };
    h.streams.push(StreamRow {
        id: String::new(),
        self_employed: false,
        kind: None,
        employer_match_cents: 0,
        hsa_cents: 0,
        label: "Stock vest".into(),
        person: 0,
        annual_cents: 40_000_000,
        start_year: Some(2028),
        end_year: Some(2028),
        contribution_cents: 0,
        ..Default::default()
    });
    app.save_household(&h).unwrap();
    let (plan, _) = app.plan(TODAY()).unwrap();
    let vest = plan
        .streams
        .iter()
        .find(|s| s.label == "Stock vest")
        .unwrap();
    assert_eq!((vest.start_year, vest.end_year), (2028, 2028));
    assert!(
        plan.streams.iter().all(|s| s.label != "Salary"),
        "zero-income stream is skipped"
    );
    let with = run(&app);
    assert!(with.p50_cents > without.p50_cents);
    // The vest year shows more earned-then-saved balance than the year before it.
    let y = |r: &quickplan::QuickPlanResult, yr| {
        r.years.iter().find(|p| p.year == yr).unwrap().balance_cents
    };
    assert!(y(&with, 2028) - y(&with, 2027) > y(&without, 2028) - y(&without, 2027));
}

#[test]
fn someone_already_past_retirement_age_has_no_default_salary() {
    let app = app();
    let mut h = app.household().unwrap();
    h.people[0].retire_age = 45; // already there
    app.save_household(&h).unwrap();
    let (plan, _) = app.plan(TODAY()).unwrap();
    assert!(plan.streams.is_empty());
}

#[test]
fn a_profile_saved_by_the_first_version_still_loads() {
    let app = app();
    let legacy = r#"{"birthDate":"1981-06-15","retireAge":62,"filing":"married_joint","state":"TX",
        "salaryCents":18000000,"contributionCents":2350000,"spendingCents":9000000,"cashCents":3000000,
        "taxableCents":15000000,"traditionalCents":60000000,"rothCents":12000000,"ssAnnualCents":3800000,
        "picks":{"real_return":"Cautious"}}"#;
    app.db().set_setting("household", legacy).unwrap();
    let h = app.household().unwrap();
    assert_eq!(h.people.len(), 1);
    assert_eq!(h.people[0].name, "You");
    assert_eq!(h.streams[0].label, "Salary");
    assert_eq!(h.streams[0].annual_cents, 18_000_000);
    assert_eq!(h.picks["real_return"], "Cautious");
    // saving rewrites it in the new shape
    app.save_household(&h).unwrap();
    assert!(app
        .db()
        .get_setting("household")
        .unwrap()
        .unwrap()
        .contains("\"people\""));
}

#[test]
fn an_expired_trial_cannot_change_the_profile_but_can_still_read_it() {
    let app = app();
    app.license_status(d(2026, 1, 1)).unwrap(); // trial began long ago
    assert!(app.save_household(&Household::sample()).is_err());
    assert!(app.household().is_ok());
    assert!(app.assumptions().is_ok());
}

#[test]
fn the_pre_tax_owner_share_can_be_set_and_is_checked() {
    let app = app();
    let mut h = app.household().unwrap();
    h.people.push(second_person());
    // Without a share, the split follows pay; the sample's salary is the first person's.
    app.save_household(&h).unwrap();
    let (plan, _) = app.plan(TODAY()).unwrap();
    // (Raw pay figures; the planner normalizes them.)
    assert!(plan.traditional_split[0] > 0.0);
    assert_eq!(plan.traditional_split[1], 0.0);
    // A quarter for the first person, the rest for the second.
    h.traditional_first_bp = Some(2_500);
    app.save_household(&h).unwrap();
    assert_eq!(app.household().unwrap().traditional_first_bp, Some(2_500));
    let (plan, _) = app.plan(TODAY()).unwrap();
    assert_eq!(plan.traditional_split, vec![0.25, 0.75]);
    // Out of range is refused.
    h.traditional_first_bp = Some(12_000);
    assert!(app.save_household(&h).is_err());
    // With one person the share is ignored.
    h.people.pop();
    h.traditional_first_bp = Some(0);
    app.save_household(&h).unwrap();
    let (plan, _) = app.plan(TODAY()).unwrap();
    assert!(plan.traditional_split.len() <= 1);
}

#[test]
fn a_planned_move_reaches_the_plan_and_is_checked() {
    use fin_app::household::MoveRow;
    let today = fin_core::NaiveDate::from_ymd_opt(2026, 11, 16).unwrap();
    let app = fin_app::App::in_memory()
        .unwrap()
        .with_clock(|| fin_core::NaiveDate::from_ymd_opt(2026, 11, 16).unwrap());
    let mut h = app.household().unwrap();
    h.state = "CA".into();
    h.move_to = Some(MoveRow {
        year: 2032,
        state: "fl".into(),
    });
    app.save_household(&h).unwrap();
    let plan = app.household().unwrap().plan_input(today).unwrap();
    let m = plan.moved_to.unwrap();
    assert_eq!((m.year, m.state.as_str()), (2032, "FL"));
    // Moving to the same state is no move.
    h.move_to = Some(MoveRow {
        year: 2032,
        state: "CA".into(),
    });
    assert!(h.plan_input(today).unwrap().moved_to.is_none());
    h.move_to = Some(MoveRow {
        year: 2032,
        state: "Florida".into(),
    });
    assert!(app.save_household(&h).is_err());
}

#[test]
fn a_switched_off_event_stays_listed_but_leaves_the_plan() {
    use fin_app::household::{EventRow, Household};
    let today = fin_core::NaiveDate::from_ymd_opt(2026, 11, 16).unwrap();
    let mut h = Household::sample();
    h.events.push(EventRow {
        id: String::new(),
        label: "Boat".into(),
        year: 2030,
        cents: 5_000_000,
        off: false,
        pay_from: None,
    });
    let on = h.plan_input(today).unwrap();
    assert!(on
        .one_time_costs
        .iter()
        .any(|c| c.year == 2030 && c.amount.cents() == 5_000_000));
    h.events[0].off = true;
    let off = h.plan_input(today).unwrap();
    assert!(!off
        .one_time_costs
        .iter()
        .any(|c| c.amount.cents() == 5_000_000));
    // Saved without the flag when on, so older versions read it the same way.
    h.events[0].off = false;
    assert!(!serde_json::to_string(&h).unwrap().contains("\"off\""));
}

#[test]
fn held_accounts_reach_the_plan_and_bad_ages_are_refused() {
    use fin_app::household::HoldRow;
    let app = app();
    let mut h = app.household().unwrap();
    h.hold = Some(HoldRow {
        taxable: None,
        traditional: Some(60),
        roth: Some(65),
    });
    app.save_household(&h).unwrap();
    let plan = app.household().unwrap().plan_input(TODAY()).unwrap();
    assert_eq!(plan.hold.traditional, Some(60));
    assert_eq!(plan.hold.roth, Some(65));
    assert_eq!(plan.hold.taxable, None);
    // Nothing held back is the default, and old saved households read the same way.
    h.hold = None;
    assert!(h.plan_input(TODAY()).unwrap().hold.is_empty());
    h.hold = Some(HoldRow {
        traditional: Some(0),
        ..Default::default()
    });
    assert!(app.save_household(&h).is_err());
}

/// Before 0.8.1 the worked example was shown to new users and saved whole the first time any
/// field was saved. Those households are cleaned once, on load.
#[test]
fn sample_money_saved_by_older_versions_is_cleared_once() {
    let app = App::in_memory().unwrap().with_clock(|| d(2026, 11, 16));
    let mut old = Household::sample();
    old.people[0].birth_date = "1970-03-02".into(); // the person did fix their birth date
    old.state = "WA".into();
    app.db()
        .set_setting("household", &serde_json::to_string(&old).unwrap())
        .unwrap();
    let h = app.household().unwrap();
    assert!(!h.has_money(), "no invented money left: {h:?}");
    assert_eq!(h.people[0].birth_date, "1970-03-02");
    assert_eq!(h.state, "WA");
    assert!(app.plan_needs_setup().unwrap());
    // Once only: money entered afterwards stays, even if it matches the example.
    let mut mine = h.clone();
    mine.traditional_cents = Household::sample().traditional_cents;
    mine.cash_cents = Household::sample().cash_cents;
    app.save_household(&mine).unwrap();
    assert_eq!(
        app.household().unwrap().traditional_cents,
        mine.traditional_cents
    );
}

#[test]
fn a_real_household_sharing_a_round_number_with_the_example_is_left_alone() {
    let mut h = Household::sample();
    h.streams[0].annual_cents = 9_500_000;
    h.taxable_cents = 4_000_000;
    h.traditional_cents = 31_000_000;
    h.spending_cents = 6_000_000;
    // Cash ($30K), Roth ($120K) and Social Security still match the example: only 3 of 7.
    let before = h.clone();
    assert!(!h.clear_sample_money());
    assert_eq!(h, before);
}

#[test]
fn a_partly_edited_sample_loses_only_the_amounts_still_at_the_example() {
    let mut h = Household::sample();
    h.cash_cents = 1_234_500; // edited; the other six are still the example's
    assert!(h.clear_sample_money());
    assert_eq!(h.cash_cents, 1_234_500);
    assert!(h.streams.is_empty());
    assert_eq!(
        h.traditional_cents + h.taxable_cents + h.roth_cents + h.spending_cents,
        0
    );
    assert_eq!(h.people[0].ss_annual_cents, 0);
}
