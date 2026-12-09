use fin_app::household::{Household, PersonRow};
use fin_app::plan_summary::summarize;
use fin_app::App;
use fin_core::NaiveDate;
use fin_plan::quickplan;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 9).unwrap()
}

fn app() -> App {
    App::in_memory().unwrap().with_clock(today)
}

fn result_for(h: &Household) -> quickplan::QuickPlanResult {
    let plan = h.plan_input(today()).unwrap();
    quickplan::run_plan(&plan, &h.picks, 200).unwrap()
}

#[test]
fn the_example_plan_says_so() {
    let s = app().plan_summary().unwrap();
    assert!(s.example);
    assert!(
        s.sentence.starts_with("Example plan: You can retire at 62"),
        "{}",
        s.sentence
    );
    assert!(s.sentence.contains("a month (in today's dollars)"));
    assert!(s
        .sentence
        .ends_with("Enter your own household on the Retirement page."));
    assert_eq!(s.monthly_spending_cents, 9_000_000 / 12);
    assert!(s.sentence.contains("$7,500"));
}

#[test]
fn a_saved_plan_reads_as_your_own() {
    let a = app();
    let h = Household::sample();
    a.save_household(&h).unwrap();
    let s = a.plan_summary().unwrap();
    assert!(!s.example);
    assert!(s.sentence.starts_with("You can retire at 62"));
    let pct = (s.success_rate * 100.0).round() as i64;
    assert!(s.sentence.contains(&format!(
        "{pct}% chance the money lasts to {}",
        s.horizon_age
    )));
    assert_eq!(s.retire_age, Some(62));
    let want = if s.success_rate >= 0.85 {
        "good"
    } else if s.success_rate >= 0.65 {
        "ok"
    } else {
        "bad"
    };
    assert_eq!(s.tone, want);
}

#[test]
fn couples_name_both_people() {
    let mut h = Household::sample();
    h.people[0].name = "Ana".into();
    let mut b: PersonRow = h.people[0].clone();
    b.name = "Sam".into();
    b.retire_age = 64;
    h.people.push(b);
    let s = summarize(&h, &result_for(&h), today(), false).unwrap();
    assert!(
        s.sentence
            .starts_with("If Ana retires at 62 and Sam at 64, you can spend"),
        "{}",
        s.sentence
    );
}

#[test]
fn someone_already_retired_gets_no_retirement_age() {
    let mut h = Household::sample();
    h.people[0].birth_date = "1956-01-01".into();
    h.people[0].retire_age = 70;
    let s = summarize(&h, &result_for(&h), today(), false).unwrap();
    assert_eq!(s.retire_age, None);
    assert!(
        s.sentence.starts_with("Spending $7,500 a month"),
        "{}",
        s.sentence
    );
}

#[test]
fn a_plan_that_runs_out_says_when() {
    let mut h = Household::sample();
    h.spending_cents = 40_000_000;
    let r = result_for(&h);
    assert!(r.depleted_year.is_some());
    let s = summarize(&h, &r, today(), false).unwrap();
    assert!(
        s.sentence
            .contains("On the average path it runs out around age"),
        "{}",
        s.sentence
    );
    assert_eq!(s.tone, "bad");
}
