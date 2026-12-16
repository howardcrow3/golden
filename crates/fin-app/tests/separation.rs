//! Separation: the partner's income leaves, accounts are divided, filing changes, support and
//! costs are cash flows, and it can be tried as an alternate plan.
use fin_app::household::{ChildRow, Household, PersonRow};
use fin_app::separation::SeparationRow;
use fin_app::App;
use fin_core::NaiveDate;
use fin_plan::projection::project_constant;
use fin_plan::tax::FilingStatus;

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
    let mut job = h.streams[0].clone();
    job.label = "Sam's job".into();
    job.person = 1;
    job.annual_cents = 9_000_000;
    h.streams.push(job);
    h
}

fn sep(year: i32) -> SeparationRow {
    SeparationRow {
        on: true,
        person: 1,
        year,
        children_with_you: true,
        ..Default::default()
    }
}

#[test]
fn off_or_missing_changes_nothing() {
    let h = couple();
    let base = h.plan_input(today()).unwrap();
    let mut off = couple();
    off.separation = Some(SeparationRow {
        on: false,
        ..sep(2030)
    });
    let p = off.plan_input(today()).unwrap();
    assert!(p.separation.is_none());
    assert_eq!(p.one_time_costs, base.one_time_costs);
}

#[test]
fn the_partner_leaves_the_accounts_split_and_filing_changes() {
    let mut h = couple();
    h.children = vec![ChildRow {
        name: "Kim".into(),
        birth_year: 2020,
        ..Default::default()
    }];
    h.separation = Some(SeparationRow {
        costs_cents: 2_000_000,
        child_support_cents: -1_200_000,
        alimony_cents: 600_000,
        alimony_until: Some(2031),
        ..sep(2030)
    });
    let p = h.plan_input(today()).unwrap();
    let s = p.separation.as_ref().unwrap();
    assert_eq!(s.partner, 1);
    assert_eq!(s.keep, 0.5);
    // Kim turns 17 in 2037: head of household through then.
    assert_eq!(s.dependent_until, Some(2037));
    assert_eq!(
        s.filing(FilingStatus::MarriedJoint, 2036),
        FilingStatus::HeadOfHousehold
    );
    let flows = h.separation.as_ref().unwrap().flows(&h.children);
    let at = |y: i32| -> i64 {
        flows
            .iter()
            .filter(|c| c.year == y)
            .map(|c| c.amount.cents())
            .sum()
    };
    // Costs, alimony paid, support received (untaxed).
    assert_eq!(at(2030), 2_000_000 + 600_000 - 1_200_000);
    assert_eq!(at(2031), 600_000 - 1_200_000);
    assert_eq!(at(2032), -1_200_000);
    assert_eq!(at(2038), 0);
    // They are in the plan's costs.
    assert!(flows.iter().all(|f| p.one_time_costs.contains(f)));

    // The projection: Sam's pay stops in 2030, and the plan holds less money from then.
    let together = couple().plan_input(today()).unwrap();
    let a = project_constant(&together, 0.04);
    let b = project_constant(&p, 0.04);
    let row = |pr: &fin_plan::projection::Projection, y: i32| {
        pr.rows.iter().find(|r| r.year == y).unwrap().clone()
    };
    assert_eq!(row(&a, 2029).earned, row(&b, 2029).earned);
    assert!(row(&b, 2030).earned < row(&a, 2030).earned);
    assert!(row(&b, 2030).end_balance < row(&a, 2030).end_balance);
    assert!(row(&b, 2030).spending < row(&a, 2030).spending);
}

#[test]
fn bad_settings_are_refused_in_plain_words() {
    let mut h = couple();
    h.separation = Some(SeparationRow {
        person: 0,
        ..sep(2030)
    });
    assert!(h.plan_input(today()).unwrap_err().contains("partner"));
    h.separation = Some(SeparationRow {
        keep_bp: Some(12_000),
        ..sep(2030)
    });
    assert!(h.plan_input(today()).unwrap_err().contains("0% to 100%"));
    let mut single = Household::sample();
    single.separation = Some(sep(2030));
    assert!(single
        .plan_input(today())
        .unwrap_err()
        .contains("two adults"));
}

#[test]
fn defaults_with_no_data_entry_and_an_alternate_plan_to_compare() {
    let a = App::in_memory().unwrap().with_clock(today);
    // One person: nothing to show.
    assert!(a.separation_outlook().unwrap().is_none());
    a.save_household(&couple()).unwrap();
    let (row, o) = a.separation_outlook().unwrap().unwrap();
    assert_eq!(row.year, 2028);
    assert!(!row.on);
    assert_eq!(o.partner, "Sam");
    assert_eq!(o.yours_cents + o.theirs_cents, 90_000_000);
    assert_eq!(o.yours_cents, 45_000_000);
    assert_eq!(o.their_income_cents, 9_000_000);
    assert_eq!(o.your_spending_cents, 6_390_000);
    assert_eq!(o.filing_after, "single");

    let id = a.plan_separation(row.clone()).unwrap();
    let alt = a.household_for(Some(id)).unwrap();
    assert!(alt.separation.as_ref().unwrap().on);
    assert!(a.household_for(None).unwrap().separation.is_none());
    // A second one gets its own name.
    let id2 = a.plan_separation(row).unwrap();
    assert_ne!(id, id2);
}
