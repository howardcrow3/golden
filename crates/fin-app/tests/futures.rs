//! The Simulated futures screen: works with no data (example plan), and replays a future.
use fin_app::futures::{detail, explore};
use fin_app::App;
use fin_core::NaiveDate;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 16).unwrap()
}

#[test]
fn with_no_data_it_explores_the_example_plan() {
    let app = App::in_memory().unwrap().with_clock(today);
    let i = app.futures_input(today()).unwrap();
    assert!(i.example);
    let v = explore(&i, None, None).unwrap();
    assert!(v.example);
    assert_eq!(v.view.runs, v.default_runs);
    assert_eq!(v.view.seed, v.default_seed);
    assert_eq!(v.view.futures.len(), 500);
    let json = serde_json::to_value(&v).unwrap();
    assert!(json.get("futures").is_some(), "flattened view");
    assert!(json.get("successRate").is_some());
}

#[test]
fn picking_a_future_replays_it() {
    let app = App::in_memory().unwrap().with_clock(today);
    let i = app.futures_input(today()).unwrap();
    let v = explore(&i, Some(200), Some(7)).unwrap();
    let worst = &v.view.futures[v.view.worst];
    let d = detail(&i, Some(200), Some(7), worst.trial).unwrap();
    assert_eq!(d.summary.final_cents, worst.final_cents);
    assert!(!d.story.is_empty());
}
