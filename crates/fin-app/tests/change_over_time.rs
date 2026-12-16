use fin_app::household::{ChangeRow, Household};
use fin_core::NaiveDate;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 16).unwrap()
}

fn gross_in(p: &fin_plan::projection::PlanInput, year: i32) -> i64 {
    p.streams
        .iter()
        .filter(|s| s.start_year <= year && year <= s.end_year)
        .map(|s| s.annual_gross.cents())
        .sum()
}

#[test]
fn a_flat_salary_is_one_stream_as_before() {
    let p = Household::sample().plan_input(today()).unwrap();
    assert_eq!(p.streams.len(), 1);
}

#[test]
fn salary_growth_and_a_raise_reach_the_plan() {
    let mut h = Household::sample();
    h.streams[0].growth_bp = Some(200);
    h.streams[0].changes = vec![ChangeRow {
        year: 2030,
        step_bp: Some(1_000),
        growth_bp: Some(0),
        note: "Promotion".into(),
        ..Default::default()
    }];
    let p = h.plan_input(today()).unwrap();
    assert_eq!(gross_in(&p, 2026), 18_000_000);
    assert_eq!(gross_in(&p, 2027), 18_360_000);
    // 2030: four years of 2% growth, then the 10% raise; flat after.
    let y2030 = (18_000_000f64 * 1.02f64.powi(4) * 1.10).round() as i64;
    assert_eq!(gross_in(&p, 2030), y2030);
    assert_eq!(gross_in(&p, 2031), y2030);
    // The pieces never overlap.
    for y in 2026..2045 {
        let n = p
            .streams
            .iter()
            .filter(|s| s.start_year <= y && y <= s.end_year)
            .count();
        assert!(n <= 1, "{y}: {n} pieces");
    }
    // The 401(k) saving is never more than the pay.
    assert!(p
        .streams
        .iter()
        .all(|s| s.traditional_contribution <= s.annual_gross));
}

#[test]
fn a_cut_to_zero_ends_the_income_that_year() {
    let mut h = Household::sample();
    h.streams[0].changes = vec![ChangeRow {
        year: 2030,
        set_cents: Some(0),
        ..Default::default()
    }];
    let p = h.plan_input(today()).unwrap();
    assert!(gross_in(&p, 2029) > 0);
    assert_eq!(gross_in(&p, 2030), 0);
}

#[test]
fn spending_steps_become_yearly_differences() {
    let mut h = Household::sample();
    h.spending_changes = vec![
        ChangeRow {
            year: 2035,
            set_cents: Some(7_000_000),
            note: "Kids leave home".into(),
            ..Default::default()
        },
        ChangeRow {
            year: 2050,
            growth_bp: Some(-200),
            ..Default::default()
        },
    ];
    let p = h.plan_input(today()).unwrap();
    let at = |y: i32| -> i64 {
        p.one_time_costs
            .iter()
            .filter(|c| c.year == y)
            .map(|c| c.amount.cents())
            .sum()
    };
    assert_eq!(at(2034), 0);
    assert_eq!(at(2035), 7_000_000 - 9_000_000);
    assert_eq!(at(2050), 7_000_000 - 9_000_000);
    assert_eq!(at(2051), (7_000_000f64 * 0.98).round() as i64 - 9_000_000);
}

#[test]
fn bad_changes_are_refused_in_plain_words() {
    let mut h = Household::sample();
    h.spending_changes = vec![ChangeRow {
        year: 2030,
        ..Default::default()
    }];
    assert!(h
        .plan_input(today())
        .unwrap_err()
        .contains("say what changes"));
    h.spending_changes[0].growth_bp = Some(9_000);
    assert!(h.plan_input(today()).unwrap_err().contains("-50% to +50%"));
    let mut h = Household::sample();
    h.streams[0].limit_cents = Some(-1);
    assert!(h.plan_input(today()).unwrap_err().contains("limit"));
}

#[test]
fn old_saved_households_still_read() {
    let h = Household::sample();
    let json = serde_json::to_string(&h).unwrap();
    assert!(
        !json.contains("spendingChanges"),
        "empty lists are not written"
    );
    assert_eq!(Household::from_json(&json).unwrap(), h);
}
