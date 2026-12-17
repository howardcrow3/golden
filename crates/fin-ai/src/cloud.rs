//! Turtle AI cloud: the client for High Turtle's optional cloud model service
//! (`https://ai.turtlebox.studio`, contract in highturtle's `ai/README.md`).
//!
//! It sits beside the llama.cpp backend. A task goes through the same harness as on the local
//! model ([`crate::task::run_with`]): the app renders the prompt, the service answers, and the
//! answer is checked against the task's schema here and retried once when it does not fit. The
//! service never sees a model id, only a task name such as `golden.categorize`.
//!
//! There is no secret in the app. Every request is signed with the install's own Ed25519 key (the
//! one "Send feedback" already uses), and the licence buys a one-hour bearer token bound to that
//! key. HTTP and signing are passed in, so this module is tested without a network or a keychain.
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};

use crate::backend::TokenUsage;
use crate::task::{run_with, TaskOutput, TaskSpec};

/// One `POST /v1/task` answer: the model's text and what it cost.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TaskReply {
    pub text: String,
    pub credits: u32,
    pub tokens: TokenUsage,
    /// The service's name for the model (`haiku`, `sonnet`), or empty.
    pub model: String,
}

pub const BASE_URL: &str = "https://ai.turtlebox.studio";
pub const APP_ID: &str = "golden";
/// A token is renewed this long before the service says it expires.
pub const RENEW_EARLY_SECS: i64 = 300;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: &'static str,
    /// Path on [`BASE_URL`], such as `/v1/task`.
    pub path: &'static str,
    pub headers: Vec<(String, String)>,
    pub body: String,
    /// The most this request may take, when it is part of a task with a time budget. The
    /// transport uses the shorter of this and its own limit.
    pub timeout: Option<Duration>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

/// Sends one request. `Err` means it never got an answer (offline, DNS, timeout).
pub trait Transport: Send + Sync {
    fn send(&self, req: &HttpRequest) -> std::result::Result<HttpResponse, String>;
}

/// Signs `<app>.<install>.<timestamp>.<body>` with the install key: `(install hex, signature hex)`.
pub trait Signer: Send + Sync {
    fn sign(&self, timestamp: i64, body: &str) -> (String, String);
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Credits {
    pub used: u32,
    pub limit: u32,
    /// RFC 3339, when the monthly allowance starts again.
    pub resets_at: String,
}

impl Credits {
    fn from_json(v: &Value) -> Option<Credits> {
        Some(Credits {
            used: u32::try_from(v.get("used")?.as_u64()?).unwrap_or(u32::MAX),
            limit: u32::try_from(v.get("limit")?.as_u64()?).unwrap_or(u32::MAX),
            resets_at: v
                .get("resetsAt")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        })
    }
}

/// Why the cloud did not answer. Every one of these sends the work back to this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloudError {
    /// No answer at all: offline, the service unreachable, or too slow.
    Offline,
    /// `402 CREDITS`: this month's credits are used up.
    CreditsUsedUp { resets_at: Option<String> },
    /// `402 NO_PLAN`: no Turtle AI subscription and the free credits are spent.
    NoPlan,
    /// `429 RATE`.
    Busy,
    /// `503`: the service is paused or down.
    Paused,
    /// `403 LICENCE`, or no licence saved in Golden.
    Licence(String),
    /// `413 TOO_LARGE`.
    TooLarge,
    /// Anything else the service refused.
    Refused {
        status: u16,
        code: String,
        message: String,
    },
}

impl CloudError {
    /// A short stable code for the app's banners.
    pub fn code(&self) -> &'static str {
        match self {
            CloudError::Offline => "OFFLINE",
            CloudError::CreditsUsedUp { .. } => "CREDITS",
            CloudError::NoPlan => "NO_PLAN",
            CloudError::Busy => "RATE",
            CloudError::Paused => "PAUSED",
            CloudError::Licence(_) => "LICENCE",
            CloudError::TooLarge => "TOO_LARGE",
            CloudError::Refused { code, .. } if code == "INVALID" => "INVALID",
            CloudError::Refused { .. } => "REFUSED",
        }
    }

    fn from_response(status: u16, body: &str) -> CloudError {
        let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
        let code = v
            .get("error_code")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let message = v
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        match (status, code.as_str()) {
            (402, "NO_PLAN") => CloudError::NoPlan,
            (402, _) => CloudError::CreditsUsedUp {
                resets_at: v
                    .pointer("/credits/resetsAt")
                    .and_then(Value::as_str)
                    .map(String::from),
            },
            (429, _) => CloudError::Busy,
            (503, _) | (502, _) | (504, _) => CloudError::Paused,
            (403, _) => CloudError::Licence(if message.is_empty() {
                "Turtle AI didn't accept this licence.".into()
            } else {
                message
            }),
            (413, _) => CloudError::TooLarge,
            _ => CloudError::Refused {
                status,
                code,
                message,
            },
        }
    }
}

impl std::fmt::Display for CloudError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CloudError::Offline => write!(f, "Turtle AI cloud isn't reachable."),
            CloudError::CreditsUsedUp { .. } => {
                write!(f, "This month's Turtle AI cloud credits are used up.")
            }
            CloudError::NoPlan => write!(
                f,
                "The free Turtle AI credits are used up. Add Turtle AI to keep using the cloud."
            ),
            CloudError::Busy => write!(f, "Turtle AI cloud is busy. Try again in a minute."),
            CloudError::Paused => write!(f, "Turtle AI cloud is paused for now."),
            CloudError::Licence(m) => write!(f, "{m}"),
            CloudError::TooLarge => write!(f, "That was too much to send to Turtle AI cloud."),
            CloudError::Refused {
                status, message, ..
            } => {
                if message.is_empty() {
                    write!(f, "Turtle AI cloud answered {status}.")
                } else {
                    write!(f, "{message}")
                }
            }
        }
    }
}

/// A cloud run that failed, with the credits its earlier attempts already cost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudRunError {
    pub error: CloudError,
    pub credits_spent: u32,
    /// Tokens the attempts that did answer read and wrote, together.
    pub tokens: TokenUsage,
    /// The service's name for the model that answered last (`haiku`, `sonnet`), if any did.
    pub model: String,
}

/// How long one task may spend in the cloud, across sign-in and retries, before the next attempt
/// is skipped and the work goes back to this computer.
pub const TASK_BUDGET: std::time::Duration = std::time::Duration::from_secs(30);

/// One cloud answer, already checked against the task's schema.
#[derive(Debug, Clone, PartialEq)]
pub struct CloudAnswer {
    pub output: TaskOutput,
    /// Credits the attempts cost, together.
    pub credits_spent: u32,
    /// Tokens the attempts read and wrote, together, as the service reported them.
    pub tokens: TokenUsage,
    /// The service's name for the model that answered (`haiku`, `sonnet`).
    pub model: String,
    /// The account's credits after the last attempt.
    pub credits: Option<Credits>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    /// `turtle-ai`, `turtle-ai-ceevee` or `trial`.
    pub plan: String,
    pub credits: Option<Credits>,
}

struct Session {
    licence: String,
    token: String,
    expires_at: i64,
    plan: String,
}

/// Parse `2026-11-28T23:30:00Z` (or with an offset) to unix seconds.
fn unix_of(rfc3339: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(rfc3339)
        .ok()
        .map(|d| d.timestamp())
}

pub struct CloudClient {
    transport: Arc<dyn Transport>,
    signer: Arc<dyn Signer>,
    app_version: String,
    platform: String,
    clock: fn() -> i64,
    budget: Duration,
    session: Mutex<Option<Session>>,
    credits: Mutex<Option<Credits>>,
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl CloudClient {
    pub fn new(
        transport: Arc<dyn Transport>,
        signer: Arc<dyn Signer>,
        app_version: &str,
        platform: &str,
    ) -> CloudClient {
        CloudClient {
            transport,
            signer,
            app_version: app_version.to_string(),
            platform: platform.to_string(),
            clock: now_unix,
            budget: TASK_BUDGET,
            session: Mutex::new(None),
            credits: Mutex::new(None),
        }
    }

    /// Replace the clock (tests).
    pub fn with_clock(mut self, clock: fn() -> i64) -> CloudClient {
        self.clock = clock;
        self
    }

    /// Replace the time budget of one task (tests).
    pub fn with_budget(mut self, budget: Duration) -> CloudClient {
        self.budget = budget;
        self
    }

    /// The credits the service last reported, without asking it.
    pub fn last_credits(&self) -> Option<Credits> {
        self.credits.lock().ok().and_then(|c| c.clone())
    }

    fn signed(
        &self,
        method: &'static str,
        path: &'static str,
        body: String,
        token: Option<&str>,
        deadline: Option<Instant>,
    ) -> HttpRequest {
        let ts = (self.clock)();
        let (install, sig) = self.signer.sign(ts, &body);
        let mut headers = vec![
            ("content-type".to_string(), "application/json".to_string()),
            ("x-ht-app".to_string(), APP_ID.to_string()),
            ("x-ht-install".to_string(), install),
            ("x-ht-timestamp".to_string(), ts.to_string()),
            ("x-ht-signature".to_string(), sig),
        ];
        if let Some(t) = token {
            headers.push(("authorization".to_string(), format!("Bearer {t}")));
        }
        HttpRequest {
            method,
            path,
            headers,
            body,
            timeout: deadline.map(|d| d.saturating_duration_since(Instant::now())),
        }
    }

    fn send(&self, req: &HttpRequest) -> Result<HttpResponse, CloudError> {
        if req.timeout.is_some_and(|t| t.is_zero()) {
            return Err(CloudError::Offline);
        }
        self.transport.send(req).map_err(|_| CloudError::Offline)
    }

    fn remember_credits(&self, v: &Value) -> Option<Credits> {
        let c = v.get("credits").and_then(Credits::from_json);
        if let (Some(c), Ok(mut slot)) = (&c, self.credits.lock()) {
            *slot = Some(c.clone());
        }
        c
    }

    /// A token for `licence`, from the cache while it has more than five minutes left.
    fn token(
        &self,
        licence: &str,
        deadline: Option<Instant>,
    ) -> Result<(String, String), CloudError> {
        let now = (self.clock)();
        if let Ok(slot) = self.session.lock() {
            if let Some(s) = slot.as_ref() {
                if s.licence == licence && s.expires_at - RENEW_EARLY_SECS > now {
                    return Ok((s.token.clone(), s.plan.clone()));
                }
            }
        }
        let body = json!({
            "licence": licence,
            "appVersion": self.app_version,
            "platform": self.platform,
        })
        .to_string();
        let res = self.send(&self.signed("POST", "/v1/session", body, None, deadline))?;
        if res.status != 200 {
            return Err(CloudError::from_response(res.status, &res.body));
        }
        let v: Value = serde_json::from_str(&res.body).map_err(|_| CloudError::Refused {
            status: 200,
            code: "BAD_REPLY".into(),
            message: "Turtle AI cloud sent a reply Golden couldn't read.".into(),
        })?;
        let token = v
            .get("token")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
            .ok_or(CloudError::Refused {
                status: 200,
                code: "BAD_REPLY".into(),
                message: "Turtle AI cloud sent no session token.".into(),
            })?
            .to_string();
        // A missing or unreadable expiry still gives the token most of its hour.
        let expires_at = v
            .get("expiresAt")
            .and_then(Value::as_str)
            .and_then(unix_of)
            .unwrap_or(now + 3000);
        let plan = v
            .get("plan")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        self.remember_credits(&v);
        if let Ok(mut slot) = self.session.lock() {
            *slot = Some(Session {
                licence: licence.to_string(),
                token: token.clone(),
                expires_at,
                plan: plan.clone(),
            });
        }
        Ok((token, plan))
    }

    fn forget_session(&self) {
        if let Ok(mut slot) = self.session.lock() {
            *slot = None;
        }
    }

    /// Send with a token; on `401 TOKEN` (expired early, or revoked and reissued) get a new one and
    /// try once more.
    fn authed(
        &self,
        licence: &str,
        method: &'static str,
        path: &'static str,
        body: &str,
        deadline: Option<Instant>,
    ) -> Result<Value, CloudError> {
        for attempt in 0..2 {
            let (token, _) = self.token(licence, deadline)?;
            let res =
                self.send(&self.signed(method, path, body.to_string(), Some(&token), deadline))?;
            if res.status == 401 && attempt == 0 {
                self.forget_session();
                continue;
            }
            if res.status != 200 {
                return Err(CloudError::from_response(res.status, &res.body));
            }
            return serde_json::from_str(&res.body).map_err(|_| CloudError::Refused {
                status: 200,
                code: "BAD_REPLY".into(),
                message: "Turtle AI cloud sent a reply Golden couldn't read.".into(),
            });
        }
        Err(CloudError::Licence(
            "Turtle AI cloud didn't accept this computer's sign-in.".into(),
        ))
    }

    /// One `POST /v1/task`: the model's raw text and the credits it cost.
    pub fn task_once(
        &self,
        licence: &str,
        task: &str,
        prompt: &str,
        schema: &Value,
        quality: &str,
    ) -> Result<(String, u32), CloudError> {
        self.task_by(licence, task, prompt, schema, quality, None)
            .map(|r| (r.text, r.credits))
    }

    /// [`Self::task_once`], with every request finished by `deadline`.
    fn task_by(
        &self,
        licence: &str,
        task: &str,
        prompt: &str,
        schema: &Value,
        quality: &str,
        deadline: Option<Instant>,
    ) -> Result<TaskReply, CloudError> {
        let body = json!({ "task": task, "prompt": prompt, "schema": schema, "quality": quality })
            .to_string();
        let v = self.authed(licence, "POST", "/v1/task", &body, deadline)?;
        self.remember_credits(&v);
        let text = v
            .get("text")
            .and_then(Value::as_str)
            .ok_or(CloudError::Refused {
                status: 200,
                code: "BAD_REPLY".into(),
                message: "Turtle AI cloud's reply had no text in it.".into(),
            })?
            .to_string();
        let n = |ptr: &str| {
            v.pointer(ptr)
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .min(u64::from(u32::MAX)) as u32
        };
        Ok(TaskReply {
            text,
            credits: n("/usage/credits"),
            tokens: TokenUsage {
                input: n("/usage/inputTokens"),
                output: n("/usage/outputTokens"),
            },
            model: v
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        })
    }

    /// Run a harness task in the cloud as `golden.<task id>`, checked and retried exactly as on
    /// the local model. `input` fills the task's `{{input}}`.
    pub fn run_task(
        &self,
        licence: &str,
        spec: &TaskSpec,
        input: &str,
        quality: &str,
    ) -> Result<CloudAnswer, CloudRunError> {
        let schema = spec.schema_value().map_err(|e| CloudRunError {
            error: CloudError::Refused {
                status: 0,
                code: "SCHEMA".into(),
                message: e.to_string(),
            },
            credits_spent: 0,
            tokens: TokenUsage::default(),
            model: String::new(),
        })?;
        let name = format!("{APP_ID}.{}", spec.id);
        let mut spent = 0u32;
        let mut tokens = TokenUsage::default();
        let mut model = String::new();
        let mut cloud_err: Option<CloudError> = None;
        // Each request gets only the time left, so sign-in and retries together stay within it.
        let deadline = Instant::now() + self.budget;
        let out = run_with(spec, &[("input", input)], |prompt| {
            if Instant::now() >= deadline {
                cloud_err = Some(CloudError::Offline);
                return Err(crate::Error::Other(
                    "Turtle AI cloud is too slow right now.".into(),
                ));
            }
            match self.task_by(licence, &name, prompt, &schema, quality, Some(deadline)) {
                Ok(r) => {
                    spent += r.credits;
                    tokens = tokens.plus(r.tokens);
                    if !r.model.is_empty() {
                        model = r.model;
                    }
                    Ok(r.text)
                }
                Err(e) => {
                    let msg = e.to_string();
                    cloud_err = Some(e);
                    Err(crate::Error::Other(msg))
                }
            }
        });
        match (out, cloud_err) {
            (Ok(output), _) => Ok(CloudAnswer {
                output,
                credits_spent: spent,
                credits: self.last_credits(),
                tokens,
                model,
            }),
            (Err(_), Some(e)) => Err(CloudRunError {
                error: e,
                credits_spent: spent,
                tokens,
                model,
            }),
            (Err(e), None) => Err(CloudRunError {
                error: CloudError::Refused {
                    status: 200,
                    code: "INVALID".into(),
                    message: e.to_string(),
                },
                credits_spent: spent,
                tokens,
                model,
            }),
        }
    }

    /// `GET /v1/usage`, for the credit meter.
    pub fn usage(&self, licence: &str) -> Result<Usage, CloudError> {
        let v = self.authed(licence, "GET", "/v1/usage", "", None)?;
        let credits = self.remember_credits(&v);
        let plan = v
            .get("plan")
            .and_then(Value::as_str)
            .map(String::from)
            .or_else(|| {
                self.session
                    .lock()
                    .ok()
                    .and_then(|s| s.as_ref().map(|s| s.plan.clone()))
            })
            .unwrap_or_default();
        Ok(Usage { plan, credits })
    }

    /// `GET /v1/health`: `on`, `paid-only` or `off`. No sign-in needed.
    pub fn health(&self) -> Result<String, CloudError> {
        let res = self.send(&HttpRequest {
            method: "GET",
            path: "/v1/health",
            headers: vec![],
            body: String::new(),
            timeout: None,
        })?;
        if res.status != 200 {
            return Err(CloudError::from_response(res.status, &res.body));
        }
        let v: Value = serde_json::from_str(&res.body).unwrap_or(Value::Null);
        Ok(v.get("mode")
            .and_then(Value::as_str)
            .unwrap_or(if v.get("ok") == Some(&Value::Bool(true)) {
                "on"
            } else {
                "off"
            })
            .to_string())
    }
}

#[cfg(test)]
mod tests;
