//! Plan vs actual: real savings against the plan's path from a start date.
use fin_app::plan_vs_actual::PlanVsActualSettings;
use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn with_statements() -> App {
    let mut app = App::in_memory()
        .unwrap()
        .with_clock(|| d(2026, 12, 16))
        .with_sample_household();
    let mut csv = String::from("Date,Description,Amount\n");
    for m in 1..=12 {
        csv.push_str(&format!(
            "{m:02}/01/2026,ACME PAYROLL,8000.00\n{m:02}/05/2026,RENT,-3000.00\n"
        ));
    }
    app.import_statement(csv.as_bytes(), "Checking", "checking")
        .unwrap();
    app
}

#[test]
fn with_no_data_it_shows_the_example_plan_from_today() {
    let app = App::in_memory().unwrap().with_clock(|| d(2026, 12, 16));
    let v = app.plan_vs_actual().unwrap();
    assert!(v.example);
    assert_eq!(v.start_source, "today");
    assert_eq!(v.start, "2026-12-16");
    assert!(v.months.is_empty());
    assert_eq!(v.status, "no data");
    assert!(!v.ahead_path.is_empty(), "the plan's path is still drawn");
    assert_eq!(v.start_savings_cents, 0, "no invented savings");
    assert_eq!(v.inflation, v.default_inflation);
}

#[test]
fn statements_start_it_at_the_first_month_and_compare_each_month() {
    let app = with_statements();
    let v = app.plan_vs_actual().unwrap();
    assert_eq!(v.start_source, "statements");
    assert_eq!(v.start, "2026-01-01");
    assert_eq!(v.default_start, "2026-01-01");
    assert_eq!(v.months.first().unwrap().month, "2026-01");
    assert_eq!(v.months.last().unwrap().month, "2026-12");
    // December: 12 paychecks less 12 rents.
    assert_eq!(v.months.last().unwrap().actual_cents, 12 * 500_000);
    for m in &v.months {
        assert!(m.low_cents <= m.plan_cents && m.plan_cents <= m.high_cents);
    }
    assert_ne!(v.status, "no data");
    let last = v.months.last().unwrap();
    assert_eq!(v.ahead_cents, last.actual_cents - last.plan_cents);
}

#[test]
fn a_chosen_start_and_inflation_are_used_and_checked() {
    let app = with_statements();
    app.save_plan_vs_actual_settings(&PlanVsActualSettings {
        start: Some("2026-06-01".into()),
        inflation: Some(0.03),
    })
    .unwrap();
    let v = app.plan_vs_actual().unwrap();
    assert_eq!(v.start_source, "chosen");
    assert_eq!(v.start, "2026-06-01");
    assert_eq!(v.months.first().unwrap().month, "2026-06");
    assert_eq!(v.inflation, 0.03);
    // The plan starts from what was really held at the end of the start month.
    assert_eq!(v.months[0].plan_cents, v.months[0].actual_cents);
    assert!(app
        .save_plan_vs_actual_settings(&PlanVsActualSettings {
            start: Some("2030-01-01".into()),
            inflation: None
        })
        .is_err());
    assert!(app
        .save_plan_vs_actual_settings(&PlanVsActualSettings {
            start: None,
            inflation: Some(0.5)
        })
        .is_err());
    assert!(app
        .save_plan_vs_actual_settings(&PlanVsActualSettings {
            start: Some("June".into()),
            inflation: None
        })
        .is_err());
    // Back to the defaults.
    app.save_plan_vs_actual_settings(&PlanVsActualSettings::default())
        .unwrap();
    assert_eq!(app.plan_vs_actual().unwrap().start_source, "statements");
}

#[test]
fn progress_tracking_sets_the_default_start() {
    let app = with_statements();
    app.start_progress_tracking().unwrap();
    let v = app.plan_vs_actual().unwrap();
    assert_eq!(v.start_source, "tracking");
    assert_eq!(v.start, "2026-12-16");
}

#[test]
fn the_first_month_matches_the_plan_exactly() {
    let v = with_statements().plan_vs_actual().unwrap();
    let first = &v.months[0];
    assert_eq!(first.plan_cents, first.actual_cents);
    assert_eq!(v.start_savings_cents, first.actual_cents);
}
