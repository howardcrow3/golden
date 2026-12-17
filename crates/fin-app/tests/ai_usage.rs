use fin_app::model::{Completer, Meter};
use fin_app::App;
use fin_core::NaiveDate;
use std::sync::Arc;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 16).unwrap()
}

/// A built-in model that counts tokens, like llama.cpp does.
struct Counting;
impl Completer for Counting {
    fn complete(&self, _p: &str) -> Result<String, String> {
        Ok("{\"changes\":[]}".into())
    }
    fn complete_task_metered(&self, t: &str, p: &str) -> (Result<String, String>, Meter) {
        (
            self.complete_task(t, p),
            Meter {
                provider: "Built-in model".into(),
                model: "qwen3-4b".into(),
                tokens: Some((300, 12)),
            },
        )
    }
}

/// Runs are stamped with the computer's clock, so ranges that must hold them end today.
fn now() -> NaiveDate {
    chrono::Local::now().date_naive()
}

#[test]
fn with_no_ai_use_the_usage_screen_has_zeros_and_says_private() {
    let app = App::in_memory().unwrap().with_clock(today);
    let u = app.ai_usage(30).unwrap();
    assert_eq!(u.total.calls, 0);
    assert!(u.by_day.is_empty() && u.by_month.is_empty() && u.recent.is_empty());
    assert_eq!(u.first_day, None);
    assert!(u.private_mode);
    assert_eq!(
        (u.from.as_str(), u.to.as_str()),
        ("2026-10-18", "2026-11-16")
    );
}

#[test]
fn local_runs_are_saved_with_counted_tokens_and_survive_the_session_list() {
    let mut app = App::in_memory().unwrap().with_clock(now);
    app.set_embedded_model(Some(Arc::new(Counting)));
    let _ = app.prepare_whatif("what if inflation is 4%", today());
    assert!(app.ai_usage_pending());
    app.flush_ai_usage().unwrap();
    assert!(!app.ai_usage_pending());
    // Clearing this session's list leaves the saved log alone.
    app.clear_ai_activity();
    let u = app.ai_usage(365).unwrap();
    assert_eq!(u.recent.len(), 1, "{:?}", u.recent);
    let c = &u.recent[0];
    assert_eq!(
        (c.engine.as_str(), c.provider.as_str(), c.model.as_str()),
        ("local", "Built-in model", "qwen3-4b")
    );
    assert_eq!(
        (c.input_tokens, c.output_tokens, c.tokens_estimated),
        (300, 12, false)
    );
    assert_eq!(c.feature, "assistant");
    assert_eq!(c.cost_micros, None, "local runs cost nothing in the cloud");
    assert!(
        u.private_mode,
        "a model on this computer keeps Private mode"
    );
    assert_eq!(
        (
            u.total.local_calls,
            u.total.cloud_calls,
            u.total.local_tokens
        ),
        (1, 0, 312)
    );
    let json = serde_json::to_string(&u).unwrap();
    assert!(!json.contains("inflation"), "no prompt text is saved");
}

#[test]
fn clearing_the_usage_history_empties_it() {
    let mut app = App::in_memory().unwrap().with_clock(now);
    app.set_embedded_model(Some(Arc::new(Counting)));
    let _ = app.prepare_whatif("what if I retire at 60", today());
    assert_eq!(app.ai_usage(30).unwrap().total.calls, 1);
    app.clear_ai_usage().unwrap();
    let u = app.ai_usage(30).unwrap();
    assert_eq!(u.total.calls, 0);
    assert!(u.recent.is_empty());
}
