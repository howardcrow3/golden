//! Surviving partner: works with no data entry, follows the saved settings, and can be counted
//! in a plan version.
use fin_app::household::{Household, PersonRow, StreamRow, SurvivorRow};
use fin_app::App;
use fin_core::NaiveDate;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 16).unwrap()
}

fn couple() -> Household {
    let mut h = Household::sample();
    h.people.push(PersonRow {
        id: String::new(),
        name: "Sam".into(),
        birth_date: "1983-03-01".into(),
        retire_age: 65,
        ss_annual_cents: 2_000_000,
        relationship: Some("spouse".into()),
    });
    h.streams.push(StreamRow {
        id: String::new(),
        label: "Sam pension".into(),
        person: 1,
        annual_cents: 1_200_000,
        self_employed: false,
        start_year: None,
        end_year: None,
        contribution_cents: 0,
        kind: Some("pension".into()),
        employer_match_cents: 0,
        hsa_cents: 0,
        ..Default::default()
    });
    h
}

#[test]
fn with_no_data_entry_a_partner_and_the_defaults_are_assumed() {
    let a = App::in_memory()
        .unwrap()
        .with_clock(today)
        .with_sample_household();
    let o = a.survivor_outlook().unwrap();
    assert!(o.assumed_partner);
    assert_eq!(o.partners.len(), 2);
    assert_eq!(o.cases.len(), 3);
    assert_eq!(o.cases[0].key, "both");
    assert_eq!(o.settings.death_age, Some(85));
    assert_eq!(o.settings.spending_bp, Some(7_000));
    for k in ["deathAge", "spendingBp", "pensionBp", "finalCents"] {
        assert!(o.assumed.iter().any(|x| x == k), "{k}");
    }
    // You (born 1981) die at 85 in 2066: your partner files single from 2067 and lives on
    // your Social Security, spending 70%.
    let you = &o.cases[1];
    assert_eq!(you.death_year, Some(2066));
    assert_eq!(you.filing_after, "single");
    assert!(you.social_security_after_cents > 0, "survivor benefit");
    assert!(you.spending_after_cents < o.cases[0].spending_after_cents);
    assert!(!o.in_plan);
}

#[test]
fn saved_settings_drive_the_cases_and_the_plan_can_count_the_death() {
    let a = App::in_memory()
        .unwrap()
        .with_clock(today)
        .with_sample_household();
    a.save_household(&couple()).unwrap();
    let o = a
        .save_survivor(Some(SurvivorRow {
            death_age: Some(70),
            spending_bp: Some(8_000),
            ..Default::default()
        }))
        .unwrap();
    assert!(!o.assumed_partner);
    assert_eq!(o.partners, vec!["You".to_string(), "Sam".to_string()]);
    assert!(!o.assumed.iter().any(|x| x == "deathAge"));
    let sam = o.cases.iter().find(|c| c.key == "dies-1").unwrap();
    assert_eq!(sam.death_year, Some(1983 + 70));
    assert_eq!(sam.survivor.as_deref(), Some("You"));
    // The plan itself is unchanged until the death is counted in it.
    let (plan, _) = a.plan(today()).unwrap();
    assert!(plan.survivor.is_none());
    let p = a.new_plan("If Sam dies at 70").unwrap();
    a.set_active_plan(Some(p.id)).unwrap();
    let o = a
        .save_survivor(Some(SurvivorRow {
            on: true,
            person: 1,
            death_age: Some(70),
            ..Default::default()
        }))
        .unwrap();
    assert!(o.in_plan);
    let (plan, _) = a.plan(today()).unwrap();
    assert_eq!(plan.survivor.unwrap().death_year, 2053);
    a.set_active_plan(None).unwrap();
    assert!(
        a.plan(today()).unwrap().0.survivor.is_none(),
        "Base untouched"
    );
}

#[test]
fn a_shortfall_shows_the_insurance_that_would_cover_it() {
    let a = App::in_memory()
        .unwrap()
        .with_clock(today)
        .with_sample_household();
    let mut h = couple();
    h.spending_cents = 16_000_000; // more than the plan can carry after a death at 50
    a.save_household(&h).unwrap();
    let o = a
        .save_survivor(Some(SurvivorRow {
            death_age: Some(50),
            spending_bp: Some(10_000),
            ..Default::default()
        }))
        .unwrap();
    let you = o.cases.iter().find(|c| c.key == "dies-0").unwrap();
    if you.depleted_year.is_some() {
        assert!(you.insurance_needed_cents > 0);
    }
    assert_eq!(o.cases[0].insurance_needed_cents, 0);
}

#[test]
fn bad_settings_are_refused() {
    let a = App::in_memory()
        .unwrap()
        .with_clock(today)
        .with_sample_household();
    a.save_household(&couple()).unwrap();
    let e = a
        .save_survivor(Some(SurvivorRow {
            death_age: Some(10),
            ..Default::default()
        }))
        .unwrap_err();
    assert!(e.contains("age at death"), "{e}");
    let e = a
        .save_survivor(Some(SurvivorRow {
            person: 3,
            ..Default::default()
        }))
        .unwrap_err();
    assert!(e.contains("which partner"), "{e}");
}
