use super::*;
use crate::backend::LlmBackend;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Replies from a script, one per request; records the prompts and grammars it was given.
struct Script {
    replies: Vec<&'static str>,
    seen: Seen,
    loaded: bool,
    last: Option<TokenUsage>,
}

impl LlmBackend for Script {
    fn load(&mut self) -> Result<()> {
        self.loaded = true;
        Ok(())
    }
    fn unload(&mut self) {
        self.loaded = false;
    }
    fn is_loaded(&self) -> bool {
        self.loaded
    }
    fn generate(
        &mut self,
        req: &GenerateRequest,
        _: &AtomicBool,
        _: &mut dyn FnMut(&str),
    ) -> Result<String> {
        self.seen
            .lock()
            .unwrap()
            .push((req.prompt.clone(), req.grammar.is_some()));
        let reply = self.replies.remove(0).to_string();
        // Count characters as tokens, so tests can predict the totals.
        self.last = Some(TokenUsage {
            input: req.prompt.len() as u32,
            output: reply.len() as u32,
        });
        Ok(reply)
    }
    fn last_usage(&self) -> Option<TokenUsage> {
        self.last
    }
}

type Seen = Arc<Mutex<Vec<(String, bool)>>>;

fn rig(replies: Vec<&'static str>) -> (ModelWorker, Seen) {
    let seen = Arc::new(Mutex::new(vec![]));
    let w = ModelWorker::spawn(
        Script {
            replies,
            seen: seen.clone(),
            loaded: false,
            last: None,
        },
        Duration::from_secs(60),
    );
    (w, seen)
}

const GOOD: &str = r#"{"changes":[{"kind":"retireAt","person":0,"age":60}]}"#;

#[test]
fn render_fills_placeholders_and_refuses_typos() {
    assert_eq!(
        render("a {{x}} b {{ y }}", &[("x", "1"), ("y", "2")]).unwrap(),
        "a 1 b 2"
    );
    assert!(render("{{missing}}", &[]).is_err());
    assert!(render("oops {{", &[]).is_err());
    // A value that looks like a placeholder is not expanded again.
    assert_eq!(render("{{x}}", &[("x", "{{y}}")]).unwrap(), "{{y}}");
}

#[test]
fn the_whatif_schema_compiles_to_a_grammar() {
    let g = WHATIF.grammar().unwrap();
    assert!(g.contains("root ::="));
    assert!(g.contains("retireAt") && g.contains("setPick"));
    assert_eq!(WHATIF.version, 3);
    assert!(g.contains("raise") && g.contains("plannedCost"));
}

#[test]
fn the_schema_accepts_good_changes_and_refuses_bad_ones() {
    let schema = WHATIF.schema_value().unwrap();
    assert!(check_output(&schema, GOOD).is_ok());
    assert!(check_output(
        &schema,
        r#"{"changes":[{"kind":"spending","cents":8000000}]}"#
    )
    .is_ok());
    for good in [
        r#"{"changes":[{"kind":"raise","person":0,"bp":300}]}"#,
        r#"{"changes":[{"kind":"plannedCost","label":"New roof","cents":2500000,"year":2028}]}"#,
        r#"{"changes":[{"kind":"plannedCost","label":"Inheritance","cents":-5000000,"year":2030}]}"#,
        r#"{"changes":[{"kind":"setBalance","account":"roth","cents":9000000}]}"#,
        r#"{"changes":[{"kind":"spendingRule","rule":"guardrails"}]}"#,
        r#"{"changes":[{"kind":"withdrawalOrder","order":"roth_first"}]}"#,
    ] {
        assert!(check_output(&schema, good).is_ok(), "{good}");
    }
    for bad in [
        r#"{"changes":[{"kind":"raise","person":0,"bp":0}]}"#,
        r#"{"changes":[{"kind":"raise","person":0}]}"#,
        r#"{"changes":[{"kind":"plannedCost","label":"","cents":5,"year":2028}]}"#,
        r#"{"changes":[{"kind":"setBalance","account":"gold","cents":5}]}"#,
        r#"{"changes":[{"kind":"setBalance","account":"roth","cents":-5}]}"#,
        r#"{"changes":[{"kind":"spendingRule","rule":"yolo"}]}"#,
        r#"{"changes":[{"kind":"withdrawalOrder","order":"random"}]}"#,
        r#"{"changes":[]}"#,
        r#"{"changes":[{"kind":"retireAt","person":0,"age":20}]}"#,
        r#"{"changes":[{"kind":"spending","cents":-5}]}"#,
        r#"{"changes":[{"kind":"fly"}]}"#,
        r#"{"nope":1}"#,
        "not json",
    ] {
        assert!(check_output(&schema, bad).is_err(), "{bad}");
    }
}

#[test]
fn a_good_first_answer_is_used_with_the_grammar_on() {
    let (w, seen) = rig(vec![GOOD]);
    let out = run_blocking(
        &w,
        &WHATIF,
        &[("input", "retire at 60")],
        Priority::Interactive,
    )
    .unwrap();
    assert_eq!(
        (out.raw.as_str(), out.attempts, out.task_id, out.version),
        (GOOD, 1, "whatif", 3)
    );
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1);
    assert!(seen[0].0 == "retire at 60" && seen[0].1);
}

#[test]
fn a_bad_answer_is_retried_once_with_the_reason() {
    let (w, seen) = rig(vec![
        r#"{"changes":[{"kind":"retireAt","person":0,"age":20}]}"#,
        GOOD,
    ]);
    let out = run_blocking(
        &w,
        &WHATIF,
        &[("input", "retire at 60")],
        Priority::Interactive,
    )
    .unwrap();
    assert_eq!(out.attempts, 2);
    let seen = seen.lock().unwrap();
    assert!(
        seen[1].0.contains("previous answer was rejected")
            && seen[1].0.contains("exactly one shape")
    );
}

#[test]
fn two_bad_answers_fail_the_task() {
    let (w, _) = rig(vec!["nope", "still nope"]);
    let e = run_blocking(&w, &WHATIF, &[("input", "x")], Priority::Interactive).unwrap_err();
    assert!(e.to_string().contains("failed after 2 attempts"));
}

#[test]
fn every_task_is_findable_and_compiles() {
    for t in ALL {
        assert_eq!(by_id(t.id).unwrap().id, t.id);
        assert!(t.grammar().unwrap().contains("root ::="), "{}", t.id);
        assert!(t.version >= 1 && t.prompt.contains("{{input}}"));
    }
    assert!(by_id("nope").is_none());
}

#[test]
fn categorize_accepts_items_and_refuses_junk() {
    let schema = CATEGORIZE.schema_value().unwrap();
    assert!(check_output(&schema, r#"{"items":[{"id":3,"category":"Dining out"}]}"#).is_ok());
    assert!(check_output(&schema, r#"{"items":[]}"#).is_ok());
    assert!(check_output(&schema, r#"{"items":[{"id":"x","category":"a"}]}"#).is_err());
    assert!(check_output(&schema, r#"{"items":[{"id":1}]}"#).is_err());
}

#[test]
fn metered_runs_add_up_the_tokens_of_every_attempt() {
    let bad = r#"{"changes":[{"kind":"retireAt","person":0,"age":20}]}"#;
    let (w, seen) = rig(vec![bad, GOOD]);
    let (out, tokens) = run_blocking_metered(
        &w,
        &WHATIF,
        &[("input", "retire at 60")],
        Priority::Interactive,
    );
    assert_eq!(out.unwrap().attempts, 2);
    let seen = seen.lock().unwrap();
    let input: usize = seen.iter().map(|(p, _)| p.len()).sum();
    assert_eq!(
        tokens,
        Some(TokenUsage {
            input: input as u32,
            output: (bad.len() + GOOD.len()) as u32
        })
    );
}

#[test]
fn an_engine_that_counts_nothing_reports_no_tokens() {
    struct Quiet;
    impl LlmBackend for Quiet {
        fn load(&mut self) -> Result<()> {
            Ok(())
        }
        fn unload(&mut self) {}
        fn is_loaded(&self) -> bool {
            true
        }
        fn generate(
            &mut self,
            _: &GenerateRequest,
            _: &AtomicBool,
            _: &mut dyn FnMut(&str),
        ) -> Result<String> {
            Ok(GOOD.into())
        }
    }
    let w = ModelWorker::spawn(Quiet, Duration::from_secs(60));
    let (out, tokens) = run_blocking_metered(&w, &WHATIF, &[("input", "x")], Priority::Interactive);
    assert!(out.is_ok());
    assert_eq!(tokens, None);
}
