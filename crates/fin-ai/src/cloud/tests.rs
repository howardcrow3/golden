use super::*;
use std::collections::VecDeque;

/// Answers from a script, in order, and records every request.
#[derive(Default)]
struct Script {
    replies: Mutex<VecDeque<std::result::Result<HttpResponse, String>>>,
    seen: Mutex<Vec<HttpRequest>>,
}

impl Script {
    fn with(replies: Vec<Reply>) -> Arc<Script> {
        Arc::new(Script {
            replies: Mutex::new(
                replies
                    .into_iter()
                    .map(|r| {
                        r.map(|(status, body)| HttpResponse {
                            status,
                            body: body.to_string(),
                        })
                        .map_err(String::from)
                    })
                    .collect(),
            ),
            seen: Mutex::new(vec![]),
        })
    }
    fn paths(&self) -> Vec<&'static str> {
        self.seen.lock().unwrap().iter().map(|r| r.path).collect()
    }
}

impl Transport for Script {
    fn send(&self, req: &HttpRequest) -> std::result::Result<HttpResponse, String> {
        self.seen.lock().unwrap().push(req.clone());
        self.replies
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Err("no more scripted replies".into()))
    }
}

struct FakeSigner;
impl Signer for FakeSigner {
    fn sign(&self, timestamp: i64, body: &str) -> (String, String) {
        ("ab".repeat(32), format!("sig:{timestamp}:{}", body.len()))
    }
}

/// A scripted reply: a status and body, or no answer at all.
type Reply<'a> = std::result::Result<(u16, &'a str), &'a str>;

fn clock() -> i64 {
    1_795_895_200 // 2026-11-28T19:46:40Z
}

fn client(t: Arc<Script>) -> CloudClient {
    CloudClient::new(t, Arc::new(FakeSigner), "1.0.0", "macos").with_clock(clock)
}

const SESSION: &str = r#"{"token":"tok1","expiresAt":"2026-11-28T20:46:40Z","plan":"turtle-ai","credits":{"used":10,"limit":1000,"resetsAt":"2026-12-01T00:00:00Z"}}"#;
const GOOD: &str = r#"{"text":"{\"changes\":[{\"kind\":\"retireAt\",\"person\":0,\"age\":60}]}","model":"haiku","usage":{"inputTokens":80,"outputTokens":20,"credits":1},"credits":{"used":11,"limit":1000,"resetsAt":"2026-12-01T00:00:00Z"}}"#;
const BAD: &str = r#"{"text":"not json","model":"haiku","usage":{"inputTokens":80,"outputTokens":20,"credits":1}}"#;

fn header<'a>(r: &'a HttpRequest, name: &str) -> Option<&'a str> {
    r.headers
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

#[test]
fn signs_every_request_and_sends_the_task_name_not_a_model() {
    let t = Script::with(vec![Ok((200, SESSION)), Ok((200, GOOD))]);
    let c = client(t.clone());
    let a = c
        .run_task("LIC", &crate::task::WHATIF, "q", "standard")
        .unwrap();
    assert_eq!(a.output.attempts, 1);
    assert_eq!(a.credits_spent, 1);
    assert_eq!(a.credits.unwrap().used, 11);
    assert_eq!(a.model, "haiku");
    assert_eq!(
        a.tokens,
        crate::backend::TokenUsage {
            input: 80,
            output: 20
        }
    );
    let seen = t.seen.lock().unwrap();
    assert_eq!(seen[0].path, "/v1/session");
    assert!(seen[0].body.contains("\"licence\":\"LIC\""));
    assert_eq!(header(&seen[0], "authorization"), None);
    for r in seen.iter() {
        assert_eq!(header(r, "x-ht-app"), Some("golden"));
        assert_eq!(header(r, "x-ht-install").map(str::len), Some(64));
        assert_eq!(header(r, "x-ht-timestamp"), Some("1795895200"));
        assert_eq!(
            header(r, "x-ht-signature"),
            Some(format!("sig:1795895200:{}", r.body.len()).as_str())
        );
    }
    assert_eq!(header(&seen[1], "authorization"), Some("Bearer tok1"));
    let body: Value = serde_json::from_str(&seen[1].body).unwrap();
    assert_eq!(body["task"], "golden.whatif");
    assert_eq!(body["prompt"], "q");
    assert_eq!(body["quality"], "standard");
    assert!(body["schema"].is_object());
    assert!(!seen[1].body.contains("haiku"));
}

#[test]
fn reuses_the_token_until_near_expiry() {
    let t = Script::with(vec![Ok((200, SESSION)), Ok((200, GOOD)), Ok((200, GOOD))]);
    let c = client(t.clone());
    c.run_task("LIC", &crate::task::WHATIF, "q", "standard")
        .unwrap();
    c.run_task("LIC", &crate::task::WHATIF, "q", "standard")
        .unwrap();
    assert_eq!(t.paths(), vec!["/v1/session", "/v1/task", "/v1/task"]);
}

#[test]
fn renews_a_token_that_expires_within_five_minutes() {
    let near = r#"{"token":"old","expiresAt":"2026-11-28T19:50:00Z","plan":"trial"}"#;
    let t = Script::with(vec![
        Ok((200, near)),
        Ok((200, GOOD)),
        Ok((200, SESSION)),
        Ok((200, GOOD)),
    ]);
    let c = client(t.clone());
    c.run_task("LIC", &crate::task::WHATIF, "q", "standard")
        .unwrap();
    c.run_task("LIC", &crate::task::WHATIF, "q", "standard")
        .unwrap();
    assert_eq!(
        t.paths(),
        vec!["/v1/session", "/v1/task", "/v1/session", "/v1/task"]
    );
}

#[test]
fn a_new_licence_gets_a_new_session() {
    let t = Script::with(vec![
        Ok((200, SESSION)),
        Ok((200, GOOD)),
        Ok((200, SESSION)),
        Ok((200, GOOD)),
    ]);
    let c = client(t.clone());
    c.run_task("A", &crate::task::WHATIF, "q", "standard")
        .unwrap();
    c.run_task("B", &crate::task::WHATIF, "q", "standard")
        .unwrap();
    assert_eq!(t.paths().iter().filter(|p| **p == "/v1/session").count(), 2);
}

#[test]
fn a_rejected_token_is_renewed_once() {
    let t = Script::with(vec![
        Ok((200, SESSION)),
        Ok((401, r#"{"error_code":"TOKEN","error":"expired"}"#)),
        Ok((200, SESSION)),
        Ok((200, GOOD)),
    ]);
    let c = client(t.clone());
    c.run_task("LIC", &crate::task::WHATIF, "q", "standard")
        .unwrap();
    assert_eq!(
        t.paths(),
        vec!["/v1/session", "/v1/task", "/v1/session", "/v1/task"]
    );
}

#[test]
fn an_answer_that_misses_the_schema_is_asked_again() {
    let t = Script::with(vec![Ok((200, SESSION)), Ok((200, BAD)), Ok((200, GOOD))]);
    let c = client(t.clone());
    let a = c
        .run_task("LIC", &crate::task::WHATIF, "q", "standard")
        .unwrap();
    assert_eq!(a.output.attempts, 2);
    assert_eq!(a.credits_spent, 2);
    // Both attempts' tokens count.
    assert_eq!(a.tokens.input, 160);
    assert_eq!(a.tokens.output, 40);
    let retry: Value = serde_json::from_str(&t.seen.lock().unwrap()[2].body).unwrap();
    assert!(retry["prompt"]
        .as_str()
        .unwrap()
        .contains("previous answer was rejected"));
}

#[test]
fn errors_are_sorted_for_the_fallback() {
    let cases: Vec<(Reply, &str)> = vec![
        (Err("dns"), "OFFLINE"),
        (
            Ok((
                402,
                r#"{"error_code":"CREDITS","error":"used up","credits":{"used":1000,"limit":1000,"resetsAt":"2026-12-01T00:00:00Z"}}"#,
            )),
            "CREDITS",
        ),
        (
            Ok((402, r#"{"error_code":"NO_PLAN","error":"x"}"#)),
            "NO_PLAN",
        ),
        (Ok((429, r#"{"error_code":"RATE","error":"x"}"#)), "RATE"),
        (
            Ok((503, r#"{"error_code":"PAUSED","error":"x"}"#)),
            "PAUSED",
        ),
        (Ok((503, "<html>")), "PAUSED"),
        (
            Ok((403, r#"{"error_code":"LICENCE","error":"revoked"}"#)),
            "LICENCE",
        ),
        (
            Ok((413, r#"{"error_code":"TOO_LARGE","error":"x"}"#)),
            "TOO_LARGE",
        ),
        (
            Ok((400, r#"{"error_code":"TASK","error":"unknown task"}"#)),
            "REFUSED",
        ),
    ];
    for (reply, code) in cases {
        let t = Script::with(vec![Ok((200, SESSION)), reply]);
        let e = client(t)
            .run_task("LIC", &crate::task::WHATIF, "q", "standard")
            .unwrap_err()
            .error;
        assert_eq!(e.code(), code, "{e:?}");
    }
}

#[test]
fn credits_used_up_says_when_they_reset() {
    let t = Script::with(vec![
        Ok((200, SESSION)),
        Ok((
            402,
            r#"{"error_code":"CREDITS","error":"used up","credits":{"used":1000,"limit":1000,"resetsAt":"2026-12-01T00:00:00Z"}}"#,
        )),
    ]);
    let e = client(t)
        .run_task("LIC", &crate::task::WHATIF, "q", "standard")
        .unwrap_err()
        .error;
    assert_eq!(
        e,
        CloudError::CreditsUsedUp {
            resets_at: Some("2026-12-01T00:00:00Z".into())
        }
    );
}

#[test]
fn a_refused_session_is_a_licence_problem() {
    let t = Script::with(vec![Ok((
        403,
        r#"{"error_code":"LICENCE","error":"This licence was refunded."}"#,
    ))]);
    let e = client(t)
        .run_task("LIC", &crate::task::WHATIF, "q", "standard")
        .unwrap_err()
        .error;
    assert_eq!(e.to_string(), "This licence was refunded.");
}

#[test]
fn usage_and_health() {
    let t = Script::with(vec![
        Ok((200, SESSION)),
        Ok((
            200,
            r#"{"plan":"trial","credits":{"used":3,"limit":50,"resetsAt":""}}"#,
        )),
        Ok((200, r#"{"ok":true,"mode":"paid-only"}"#)),
    ]);
    let c = client(t.clone());
    let u = c.usage("LIC").unwrap();
    assert_eq!(u.plan, "trial");
    assert_eq!(u.credits.unwrap().limit, 50);
    assert_eq!(c.health().unwrap(), "paid-only");
    let seen = t.seen.lock().unwrap();
    assert_eq!(seen[1].method, "GET");
    assert_eq!(seen[1].body, "");
    assert!(seen[2].headers.is_empty());
}

#[test]
fn answers_that_never_fit_count_their_credits_and_say_so() {
    let t = Script::with(vec![Ok((200, SESSION)), Ok((200, BAD)), Ok((200, BAD))]);
    let e = client(t)
        .run_task("LIC", &crate::task::WHATIF, "q", "standard")
        .unwrap_err();
    assert_eq!(e.error.code(), "INVALID");
    assert_eq!(e.credits_spent, 2);
}

#[test]
fn a_failure_after_a_paid_attempt_keeps_the_credit_count() {
    let t = Script::with(vec![
        Ok((200, SESSION)),
        Ok((200, BAD)),
        Ok((429, r#"{"error_code":"RATE","error":"x"}"#)),
    ]);
    let e = client(t)
        .run_task("LIC", &crate::task::WHATIF, "q", "standard")
        .unwrap_err();
    assert_eq!(e.error.code(), "RATE");
    assert_eq!(e.credits_spent, 1);
}

#[test]
fn huge_credit_numbers_saturate_instead_of_wrapping() {
    let c = Credits::from_json(&json!({"used": 1u64 << 40, "limit": 5, "resetsAt": ""})).unwrap();
    assert_eq!(c.used, u32::MAX);
}

/// Answers like `Script`, but each answer takes `delay`; a request with a shorter timeout gets
/// no answer once its timeout has passed.
struct Slow {
    script: Arc<Script>,
    delay: std::time::Duration,
}

impl Transport for Slow {
    fn send(&self, req: &HttpRequest) -> std::result::Result<HttpResponse, String> {
        match req.timeout {
            Some(t) if t < self.delay => {
                std::thread::sleep(t);
                self.script.seen.lock().unwrap().push(req.clone());
                Err("timed out".into())
            }
            _ => {
                std::thread::sleep(self.delay);
                self.script.send(req)
            }
        }
    }
}

#[test]
fn one_task_never_runs_past_its_budget() {
    let script = Script::with(vec![Ok((200, SESSION)), Ok((200, BAD)), Ok((200, GOOD))]);
    let slow = Arc::new(Slow {
        script: script.clone(),
        delay: std::time::Duration::from_millis(1000),
    });
    let budget = std::time::Duration::from_millis(1200);
    let c = CloudClient::new(slow, Arc::new(FakeSigner), "1.0.0", "macos")
        .with_clock(clock)
        .with_budget(budget);
    let started = std::time::Instant::now();
    let err = c
        .run_task("LIC", &crate::task::WHATIF, "q", "standard")
        .unwrap_err();
    let took = started.elapsed();
    assert_eq!(err.error, CloudError::Offline);
    assert!(
        took < budget + std::time::Duration::from_millis(400),
        "took {took:?}"
    );
    for r in script.seen.lock().unwrap().iter() {
        let t = r.timeout.expect("every request carries the time left");
        assert!(t <= budget, "{t:?}");
    }
}
