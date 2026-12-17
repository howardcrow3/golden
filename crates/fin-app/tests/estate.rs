//! The estate report on a saved household: heirs from the family, the home, a chosen year,
//! and settings that follow the plan being viewed.
use fin_app::estate::{EstateRow, HeirRow};
use fin_app::household::{ChildRow, HomeRow, Household};
use fin_app::App;
use fin_core::NaiveDate;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 16).unwrap()
}

fn kid(name: &str, birth: i32) -> ChildRow {
    ChildRow {
        name: name.into(),
        birth_year: birth,
        ..Default::default()
    }
}

fn app() -> App {
    let a = App::in_memory().unwrap().with_clock(today);
    let mut h = Household::sample();
    h.children = vec![kid("Nora", 2012), kid("Leo", 2015)];
    h.home = Some(HomeRow {
        value_cents: 60_000_000,
        basis_cents: 30_000_000,
        mortgage_balance_cents: 20_000_000,
        mortgage_rate_bp: 400,
        mortgage_years_left: 30,
        sell_year: None,
        selling_cost_bp: 600,
        replacement_cost_cents: 0,
        rent_after_cents: 0,
    });
    a.save_household(&h).unwrap();
    a
}

fn balanced(r: &fin_plan::estate_report::EstateReport) {
    let links: i64 = r.links.iter().map(|l| l.cents).sum();
    assert_eq!(links, r.gross_cents);
    assert_eq!(r.drag_cents + r.net_legacy_cents, r.gross_cents);
}

#[test]
fn the_children_inherit_at_the_end_of_the_plan() {
    let a = app();
    let v = a.estate_report(None, today()).unwrap();
    assert_eq!(v.year, v.last_year);
    assert!(v.heirs_from_family);
    let names: Vec<_> = v.report.heirs.iter().map(|h| h.name.as_str()).collect();
    assert_eq!(names, ["Nora", "Leo"]);
    assert!(v.has_home);
    // The home is in the estate and its selling costs come off it.
    assert_eq!(v.report.assets[3], 60_000_000);
    assert_eq!(v.report.selling_cents, 3_600_000);
    // The mortgage is paid off long before the end of the plan.
    balanced(&v.report);
}

#[test]
fn an_earlier_year_has_mortgage_left_and_is_clamped_to_the_plan() {
    let a = app();
    let v = a.estate_report(Some(2030), today()).unwrap();
    assert_eq!(v.year, 2030);
    assert!(v.report.debts_cents > 0, "mortgage still owed in 2030");
    assert!(v.report.final_return_cents >= 0);
    balanced(&v.report);
    let early = a.estate_report(Some(1990), today()).unwrap();
    assert_eq!(early.year, early.first_year);
}

#[test]
fn saved_heirs_and_giving_belong_to_the_viewed_plan() {
    let a = app();
    let base = a.estate_report(None, today()).unwrap();
    let p = a.new_plan("Give more").unwrap();
    a.set_active_plan(Some(p.id)).unwrap();
    let nora = base.children[0].id.clone();
    a.save_estate(&EstateRow {
        heirs: vec![HeirRow {
            child_id: Some(nora),
            name: String::new(),
            share_bp: 10_000,
            relation: "child".into(),
        }],
        charity_bp: 2_000,
        keep_home: true,
        ..Default::default()
    })
    .unwrap();
    let alt = a.estate_report(None, today()).unwrap();
    assert!(!alt.heirs_from_family);
    assert_eq!(alt.report.heirs.len(), 1);
    assert_eq!(alt.report.heirs[0].name, "Nora");
    assert_eq!(alt.report.selling_cents, 0);
    assert_eq!(alt.report.charity_cents, alt.report.gross_cents / 5);
    balanced(&alt.report);
    // Base is untouched.
    a.set_active_plan(None).unwrap();
    let again = a.estate_report(None, today()).unwrap();
    assert_eq!(again.report.charity_cents, 0);
    assert_eq!(again.report.heirs.len(), 2);
    // Bad settings are refused.
    assert!(a
        .save_estate(&EstateRow {
            charity_bp: -1,
            ..Default::default()
        })
        .is_err());
}

#[test]
fn a_counted_death_makes_it_the_survivors_estate() {
    use fin_app::household::{PersonRow, SurvivorRow};
    let a = app();
    let mut h = a.household().unwrap();
    h.people.push(PersonRow {
        name: "Sam".into(),
        birth_date: "1983-03-01".into(),
        retire_age: 65,
        ..Default::default()
    });
    a.save_household(&h).unwrap();
    let v = a.estate_report(None, today()).unwrap();
    assert!(v.couple);
    assert!(v.first_death.is_none());
    h.survivor = Some(SurvivorRow {
        on: true,
        death_age: Some(80),
        ..Default::default()
    });
    a.save_household(&h).unwrap();
    let v = a.estate_report(None, today()).unwrap();
    let d = v.first_death.unwrap();
    assert_eq!(
        (d.who.as_str(), d.year, d.survivor.as_str()),
        ("You", 2061, "Sam")
    );
    // The plan runs on to Sam's horizon.
    assert_eq!(v.last_year, 1983 + 95);
}

#[test]
fn an_unsaved_household_gets_no_estate_instead_of_the_sample_one() {
    let a = App::in_memory().unwrap().with_clock(today);
    let err = a.estate_report(None, today()).unwrap_err();
    assert_eq!(err, fin_app::estate::NOT_SET_UP);
}
