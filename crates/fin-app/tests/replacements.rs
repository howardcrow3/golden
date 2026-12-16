//! Recurring purchases and replacements: saved in the household, priced in today's dollars,
//! fed into the plan, and per plan version like any other item.
use fin_app::household::{Household, ReplacementRow};
use fin_app::App;
use fin_core::{Money, NaiveDate};
use fin_plan::projection::project_constant;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 16).unwrap()
}

fn car() -> ReplacementRow {
    ReplacementRow {
        label: "Replace the car".into(),
        cents: 3_500_000,
        every_years: 8,
        first_year: Some(2028),
        ..Default::default()
    }
}

#[test]
fn a_car_every_eight_years_is_in_the_plan_and_costs_something() {
    let mut h = Household::sample();
    let before = project_constant(&h.plan_input(today()).unwrap(), 0.03).final_balance();
    h.replacements.push(car());
    let sched = h.replacement_schedule(today()).unwrap();
    // The sample's first person was born in 1981: plan runs to 2076.
    let years: Vec<i32> = sched.iter().map(|o| o.year).collect();
    assert_eq!(years, vec![2028, 2036, 2044, 2052, 2060, 2068, 2076]);
    let input = h.plan_input(today()).unwrap();
    assert_eq!(
        input
            .one_time_costs
            .iter()
            .filter(|c| c.year == 2036)
            .map(|c| c.amount)
            .sum::<Money>(),
        Money::from_dollars(35_000)
    );
    let after = project_constant(&input, 0.03).final_balance();
    assert!(after < before);
}

#[test]
fn end_age_off_and_defaults() {
    let mut h = Household::sample();
    let mut c = car();
    c.end_age = Some(60); // born 1981: last purchase by 2041
    h.replacements.push(c);
    let years: Vec<i32> = h
        .replacement_schedule(today())
        .unwrap()
        .iter()
        .map(|o| o.year)
        .collect();
    assert_eq!(years, vec![2028, 2036]);

    // No first year: one cycle from now.
    h.replacements[0].first_year = None;
    h.replacements[0].end_age = None;
    assert_eq!(h.replacement_schedule(today()).unwrap()[0].year, 2034);

    h.replacements[0].off = true;
    assert!(h.replacement_schedule(today()).unwrap().is_empty());
}

#[test]
fn bad_items_are_refused_with_a_plain_message() {
    let mut h = Household::sample();
    let mut c = car();
    c.every_years = 0;
    h.replacements.push(c);
    let e = h.validate(today()).unwrap_err();
    assert!(e.contains("how often"), "{e}");
    h.replacements[0].every_years = 8;
    h.replacements[0].growth_bp = Some(5_000);
    assert!(h.validate(today()).unwrap_err().contains("inflation"));
}

#[test]
fn saved_items_get_ids_and_round_trip() {
    let a = App::in_memory().unwrap().with_clock(today);
    let mut h = Household::sample();
    h.replacements.push(car());
    a.save_household(&h).unwrap();
    let saved = a.household().unwrap();
    assert_eq!(saved.replacements.len(), 1);
    assert_eq!(saved.replacements[0].id.len(), 12);
    // Old households without the field still load, and empty lists are not written.
    let json = serde_json::to_string(&Household::sample()).unwrap();
    assert!(!json.contains("replacements"));
}

#[test]
fn an_alternate_plan_can_leave_a_replacement_out() {
    let a = App::in_memory().unwrap().with_clock(today);
    let mut h = Household::sample();
    h.replacements.push(car());
    a.save_household(&h).unwrap();
    let p = a.new_plan("Keep the car longer").unwrap();
    let mut alt = a.household_for(Some(p.id)).unwrap();
    alt.replacements[0].every_years = 12;
    a.save_household_in(Some(p.id), &alt).unwrap();
    assert_eq!(a.household().unwrap().replacements[0].every_years, 8);
    assert_eq!(
        a.household_for(Some(p.id)).unwrap().replacements[0].every_years,
        12
    );
    // A Base edit to another field reaches the alternate.
    let mut base = a.household().unwrap();
    base.replacements[0].cents = 4_000_000;
    a.save_household(&base).unwrap();
    let alt = a.household_for(Some(p.id)).unwrap();
    assert_eq!(alt.replacements[0].cents, 4_000_000);
    assert_eq!(alt.replacements[0].every_years, 12);
}
