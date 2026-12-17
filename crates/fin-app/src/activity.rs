//! A record of every model run, local and cloud, so the person can see what the AI did and what it
//! used: Settings, Usage reads it.
//!
//! Only metadata is kept (when, which feature and task, which engine and model, how many tokens,
//! how long, did it work, what it is estimated to cost), never the prompt or the reply. Runs are
//! held in memory as they happen and written to the encrypted database by
//! [`crate::App::flush_ai_usage`], which the app calls often and before reading the log.
use crate::model::{Completer, Meter};
use fin_db::ai_calls::AiCall;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Instant;

const KEEP: usize = 200;
/// Runs held for the database at most; past this the oldest unsaved ones are dropped.
const MAX_PENDING: usize = 5_000;

pub const PROVIDER_BUILT_IN: &str = "Built-in model";
pub const PROVIDER_LOCAL_SERVER: &str = "Local server";
pub const PROVIDER_CLOUD: &str = "Turtle AI cloud";

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEntry {
    /// Local time, `YYYY-MM-DD HH:MM:SS`.
    pub at: String,
    pub task: String,
    /// The feature the task belongs to (`assistant`, `categorize`, `explain`, ...).
    pub feature: String,
    pub ok: bool,
    pub millis: u64,
    pub prompt_chars: usize,
    pub reply_chars: usize,
    /// Why it failed, in words, for this session's list only (never saved).
    pub error: Option<String>,
    /// A short code for the failure (`OFFLINE`, `INVALID`, `NO_MODEL`, ...), which is saved.
    pub error_code: Option<String>,
    /// "local" (this computer) or "cloud" (Turtle AI).
    pub engine: String,
    /// Built-in model, Local server or Turtle AI cloud.
    pub provider: String,
    pub model: String,
    pub input_tokens: u32,
    pub output_tokens: u32,
    /// The token counts were worked out from the text's length (about four characters a token).
    pub tokens_estimated: bool,
    /// Turtle AI credits the run cost, for cloud runs.
    pub credits: Option<u32>,
    /// Estimated cost in millionths of a US dollar, for cloud runs.
    pub cost_micros: Option<i64>,
}

impl ActivityEntry {
    pub fn to_call(&self) -> AiCall {
        AiCall {
            at: self.at.clone(),
            feature: self.feature.clone(),
            task: self.task.clone(),
            engine: self.engine.clone(),
            provider: self.provider.clone(),
            model: self.model.clone(),
            input_tokens: self.input_tokens,
            output_tokens: self.output_tokens,
            tokens_estimated: self.tokens_estimated,
            millis: self.millis,
            ok: self.ok,
            error_code: self.error_code.clone(),
            cost_micros: self.cost_micros,
            credits: self.credits,
        }
    }
}

/// About four characters a token, rounded up.
pub fn estimate_tokens(chars: usize) -> u32 {
    chars.div_ceil(4).min(u32::MAX as usize) as u32
}

/// A short, stable code for a failure message, so no message text (which could quote the model's
/// answer) is saved.
pub fn error_code(message: &str) -> String {
    let m = message.to_ascii_lowercase();
    if m.contains("no model is set up") || m.contains("isn't installed") || m.contains("not found")
    {
        "NO_MODEL"
    } else if m.contains("cancelled") {
        "CANCELLED"
    } else if m.contains("failed after") || m.contains("rejected") || m.contains("didn't fit") {
        "INVALID"
    } else if m.contains("too long") || m.contains("too slow") || m.contains("took too long") {
        "TIMEOUT"
    } else if m.contains("exceeds") || m.contains("too much") {
        "TOO_LARGE"
    } else if m.contains("isn't running") || m.contains("couldn't reach") || m.contains("connect") {
        "OFFLINE"
    } else {
        "ERROR"
    }
    .into()
}

/// Facts about one finished run, turned into an entry by [`entry`].
pub struct Run<'a> {
    pub task: &'a str,
    pub prompt: &'a str,
    pub engine: &'a str,
    pub start: Instant,
    pub out: &'a Result<String, String>,
    pub meter: Meter,
    /// The cloud's failure code, when it gave one.
    pub code: Option<String>,
    pub credits: Option<u32>,
    pub cost_micros: Option<i64>,
}

/// Build the log entry for a run: counted tokens when the engine reported them, else estimated.
pub fn entry(r: Run<'_>) -> ActivityEntry {
    let prompt_chars = r.prompt.chars().count();
    let reply_chars = r.out.as_ref().map(|t| t.chars().count()).unwrap_or(0);
    let (input_tokens, output_tokens, tokens_estimated) = match r.meter.tokens {
        Some((i, o)) => (i, o, false),
        None => (
            estimate_tokens(prompt_chars),
            estimate_tokens(reply_chars),
            true,
        ),
    };
    let provider = if !r.meter.provider.is_empty() {
        r.meter.provider
    } else if r.engine == "cloud" {
        PROVIDER_CLOUD.to_string()
    } else {
        PROVIDER_BUILT_IN.to_string()
    };
    ActivityEntry {
        at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        task: r.task.to_string(),
        feature: crate::turtleai::feature_of(r.task).to_string(),
        ok: r.out.is_ok(),
        millis: r.start.elapsed().as_millis() as u64,
        prompt_chars,
        reply_chars,
        error: r.out.as_ref().err().cloned(),
        error_code: r
            .out
            .as_ref()
            .err()
            .map(|e| r.code.clone().unwrap_or_else(|| error_code(e))),
        engine: r.engine.to_string(),
        provider,
        model: r.meter.model,
        input_tokens,
        output_tokens,
        tokens_estimated,
        credits: r.credits,
        cost_micros: r.cost_micros,
    }
}

#[derive(Default)]
struct Inner {
    recent: VecDeque<ActivityEntry>,
    pending: Vec<AiCall>,
}

#[derive(Clone, Default)]
pub struct ActivityLog(Arc<Mutex<Inner>>);

impl ActivityLog {
    pub fn record(&self, e: ActivityEntry) {
        if let Ok(mut q) = self.0.lock() {
            q.pending.push(e.to_call());
            if q.pending.len() > MAX_PENDING {
                let over = q.pending.len() - MAX_PENDING;
                q.pending.drain(..over);
            }
            q.recent.push_front(e);
            q.recent.truncate(KEEP);
        }
    }

    /// Newest first: this session's runs, with failure messages.
    pub fn entries(&self) -> Vec<ActivityEntry> {
        self.0
            .lock()
            .map(|q| q.recent.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// The runs not yet written to the database, oldest first; they are no longer held here.
    pub fn take_pending(&self) -> Vec<AiCall> {
        self.0
            .lock()
            .map(|mut q| std::mem::take(&mut q.pending))
            .unwrap_or_default()
    }

    /// Put runs back that could not be saved, ahead of any newer ones.
    pub fn restore_pending(&self, mut calls: Vec<AiCall>) {
        if let Ok(mut q) = self.0.lock() {
            calls.append(&mut q.pending);
            q.pending = calls;
        }
    }

    pub fn has_pending(&self) -> bool {
        self.0
            .lock()
            .map(|q| !q.pending.is_empty())
            .unwrap_or(false)
    }

    pub fn clear(&self) {
        if let Ok(mut q) = self.0.lock() {
            q.recent.clear();
            q.pending.clear();
        }
    }
}

/// Wraps a completer so every call is logged.
pub struct Logged {
    pub inner: Arc<dyn Completer + Sync>,
    pub log: ActivityLog,
}

impl Completer for Logged {
    fn complete(&self, prompt: &str) -> Result<String, String> {
        self.complete_task("whatif", prompt)
    }
    fn complete_task(&self, task: &str, prompt: &str) -> Result<String, String> {
        self.complete_task_metered(task, prompt).0
    }
    fn complete_task_metered(&self, task: &str, prompt: &str) -> (Result<String, String>, Meter) {
        let start = Instant::now();
        let (out, meter) = self.inner.complete_task_metered(task, prompt);
        self.log.record(entry(Run {
            task,
            prompt,
            engine: "local",
            start,
            out: &out,
            meter: meter.clone(),
            code: None,
            credits: None,
            cost_micros: None,
        }));
        (out, meter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Counted;
    impl Completer for Counted {
        fn complete(&self, _: &str) -> Result<String, String> {
            Ok("{}".into())
        }
        fn complete_task_metered(&self, t: &str, p: &str) -> (Result<String, String>, Meter) {
            (
                self.complete_task(t, p),
                Meter {
                    provider: PROVIDER_LOCAL_SERVER.into(),
                    model: "llama3.2".into(),
                    tokens: Some((42, 7)),
                },
            )
        }
    }

    struct Plain(Result<String, String>);
    impl Completer for Plain {
        fn complete(&self, _: &str) -> Result<String, String> {
            self.0.clone()
        }
    }

    #[test]
    fn counted_tokens_are_kept_and_pending_until_taken() {
        let log = ActivityLog::default();
        let l = Logged {
            inner: Arc::new(Counted),
            log: log.clone(),
        };
        l.complete_task("explain", "why").unwrap();
        let e = &log.entries()[0];
        assert_eq!(
            (e.input_tokens, e.output_tokens, e.tokens_estimated),
            (42, 7, false)
        );
        assert_eq!(
            (e.feature.as_str(), e.provider.as_str(), e.model.as_str()),
            ("explain", "Local server", "llama3.2")
        );
        assert!(log.has_pending());
        let p = log.take_pending();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].task, "explain");
        assert!(!log.has_pending());
        assert_eq!(log.entries().len(), 1, "the session list keeps it");
    }

    #[test]
    fn uncounted_tokens_are_estimated_and_failures_get_a_code_only() {
        let log = ActivityLog::default();
        let l = Logged {
            inner: Arc::new(Plain(Err(
                "task whatif failed after 2 attempts: secret answer".into(),
            ))),
            log: log.clone(),
        };
        assert!(l.complete_task("whatif", "12345678").is_err());
        let e = &log.entries()[0];
        assert_eq!((e.input_tokens, e.tokens_estimated), (2, true));
        assert_eq!(e.provider, PROVIDER_BUILT_IN);
        assert_eq!(e.error_code.as_deref(), Some("INVALID"));
        let saved = log.take_pending();
        let text = serde_json::to_string(&saved[0]).unwrap();
        assert!(
            !text.contains("secret"),
            "the message text is never saved: {text}"
        );
    }

    #[test]
    fn restored_runs_go_back_ahead_of_newer_ones() {
        let log = ActivityLog::default();
        let l = Logged {
            inner: Arc::new(Plain(Ok("{}".into()))),
            log: log.clone(),
        };
        l.complete_task("explain", "a").unwrap();
        let first = log.take_pending();
        l.complete_task("categorize", "b").unwrap();
        log.restore_pending(first);
        let all = log.take_pending();
        assert_eq!(
            all.iter().map(|c| c.task.as_str()).collect::<Vec<_>>(),
            ["explain", "categorize"]
        );
    }

    #[test]
    fn error_codes_cover_the_usual_failures() {
        assert_eq!(
            error_code("No model is set up on this computer yet."),
            "NO_MODEL"
        );
        assert_eq!(error_code("cancelled"), "CANCELLED");
        assert_eq!(error_code("The model took too long to answer."), "TIMEOUT");
        assert_eq!(error_code("something odd"), "ERROR");
    }
}
