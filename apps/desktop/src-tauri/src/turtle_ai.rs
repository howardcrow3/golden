//! Turtle AI cloud in the desktop app: the HTTP transport and install-key signer for
//! `fin_ai::cloud`, the bridge into `fin_app::turtleai`'s router, and the Settings, AI commands.
//! Requests are signed with the same per-install key "Send feedback" uses.
use std::sync::{Arc, Mutex};

use fin_ai::cloud::{CloudClient, CloudError, CloudRunError, HttpRequest, HttpResponse, Signer, Transport, BASE_URL};
use fin_app::turtleai::{AiNotice, AiSettings, AiSettingsInput, CloudBackend, CloudFailure, CloudReply, CloudUsage};
use fin_app::App as Core;
use tauri::Manager;

/// How long one cloud request may take before the work goes back to this computer.
const TIMEOUT_SECS: u64 = 20;

struct HttpTransport;

impl Transport for HttpTransport {
    fn send(&self, req: &HttpRequest) -> Result<HttpResponse, String> {
        let req = req.clone();
        // A task's request gets only what is left of the task's time budget.
        let limit = std::time::Duration::from_secs(TIMEOUT_SECS);
        let timeout = req.timeout.map_or(limit, |t| t.min(limit));
        // reqwest's blocking client may not run on an async runtime thread, and some callers are
        // on one, so each request gets its own short-lived thread.
        std::thread::spawn(move || {
            let client = reqwest::blocking::Client::builder()
                .timeout(timeout)
                .connect_timeout(std::time::Duration::from_secs(5).min(timeout))
                .build()
                .map_err(|e| e.to_string())?;
            let url = format!("{BASE_URL}{}", req.path);
            let mut b = match req.method {
                "GET" => client.get(&url),
                _ => client.post(&url).body(req.body.clone()),
            };
            for (k, v) in &req.headers {
                b = b.header(k.as_str(), v.as_str());
            }
            let res = b.send().map_err(|e| e.to_string())?;
            let status = res.status().as_u16();
            let len = res.content_length();
            let body = fin_ai::http_body::read_capped(res, len, fin_ai::http_body::MAX_AI_REPLY)?;
            Ok(HttpResponse { status, body })
        })
        .join()
        .map_err(|_| "the request thread stopped".to_string())?
    }
}

/// Signs with this install's keychain key, read once.
struct InstallSigner(Mutex<Option<ed25519_dalek::SigningKey>>);

impl Signer for InstallSigner {
    fn sign(&self, timestamp: i64, body: &str) -> (String, String) {
        let mut slot = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_none() {
            match crate::feedback::install_key() {
                Ok(k) => *slot = Some(k),
                Err(e) => log::warn!("Turtle AI cloud: {e}"),
            }
        }
        match slot.as_ref() {
            Some(key) => fin_license::feedback::sign(key, timestamp, body),
            // The keychain couldn't be read: nothing is saved or kept, so it is asked again next
            // time. This request is signed with a throwaway key, which the service turns down,
            // and the work stays on this computer.
            None => fin_license::feedback::sign(&fin_license::feedback::new_key(), timestamp, body),
        }
    }
}

pub struct TurtleCloud {
    client: CloudClient,
}

impl TurtleCloud {
    pub fn new(app_version: &str) -> TurtleCloud {
        let platform = if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "macos") {
            "macos"
        } else {
            "linux"
        };
        TurtleCloud {
            client: CloudClient::new(
                Arc::new(HttpTransport),
                Arc::new(InstallSigner(Mutex::new(None))),
                app_version,
                platform,
            ),
        }
    }
}

/// What a cloud run used, with its estimated cost.
fn usage_of(model: &str, tokens: fin_ai::TokenUsage, credits: u32) -> CloudUsage {
    CloudUsage {
        model: model.to_string(),
        input_tokens: tokens.input,
        output_tokens: tokens.output,
        cost_micros: fin_ai::prices::cloud_cost_micros(model, tokens, Some(credits).filter(|c| *c > 0)),
    }
}

fn failure(r: CloudRunError) -> CloudFailure {
    let usage = Box::new(usage_of(&r.model, r.tokens, r.credits_spent));
    let e = r.error;
    CloudFailure {
        code: e.code().to_string(),
        message: e.to_string(),
        resets_at: match &e {
            CloudError::CreditsUsedUp { resets_at } => resets_at.clone(),
            _ => None,
        },
        credits_spent: r.credits_spent,
        usage,
    }
}

impl CloudBackend for TurtleCloud {
    fn complete_task(&self, licence: &str, task: &str, prompt: &str) -> Result<CloudReply, CloudFailure> {
        let spec = fin_ai::task::by_id(task).ok_or_else(|| CloudFailure {
            code: "REFUSED".into(),
            message: format!("unknown model task {task}"),
            resets_at: None,
            credits_spent: 0,
            usage: Box::default(),
        })?;
        let a = self.client.run_task(licence, spec, prompt, "standard").map_err(failure)?;
        Ok(CloudReply {
            usage: usage_of(&a.model, a.tokens, a.credits_spent),
            text: a.output.raw,
            credits_spent: a.credits_spent,
            credits_used: a.credits.as_ref().map(|c| c.used),
            credits_limit: a.credits.as_ref().map(|c| c.limit),
        })
    }
}

type Shared<'a> = tauri::State<'a, Mutex<Core>>;

fn lock<'a>(s: &'a Shared<'_>) -> Result<std::sync::MutexGuard<'a, Core>, String> {
    Ok(s.lock().unwrap_or_else(|e| e.into_inner()))
}

#[tauri::command]
pub fn ai_settings(state: Shared) -> Result<AiSettings, String> {
    lock(&state)?.ai_settings()
}

#[tauri::command]
pub fn set_ai_settings(state: Shared, input: AiSettingsInput) -> Result<AiSettings, String> {
    lock(&state)?.set_ai_settings(&input)
}

#[tauri::command]
pub fn ai_notice(state: Shared) -> Result<Option<AiNotice>, String> {
    Ok(lock(&state)?.ai_notice())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudStatus {
    /// The service answered and is taking requests ("on"), only from subscribers ("paid-only"),
    /// or not at all ("off" or unreachable).
    pub mode: String,
    pub has_licence: bool,
    /// "turtle-ai", "turtle-ai-ceevee", "trial", or "" when unknown.
    pub plan: String,
    pub credits: Option<fin_ai::cloud::Credits>,
    /// Why the plan or credits could not be read, in words.
    pub problem: Option<String>,
    pub notice: Option<AiNotice>,
}

/// The plan and credit meter for Settings, AI. Network calls run with Golden's data unlocked.
#[tauri::command]
pub async fn ai_cloud_status(app: tauri::AppHandle) -> Result<CloudStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (licence, notice) = {
            let state = app.state::<Mutex<Core>>();
            let core = state.lock().unwrap_or_else(|e| e.into_inner());
            (core.ai_licence(), core.ai_notice())
        };
        let cloud = app.state::<Arc<TurtleCloud>>().inner().clone();
        let mode = cloud.client.health().unwrap_or_else(|_| "unreachable".into());
        let mut status = CloudStatus {
            mode,
            has_licence: licence.is_some(),
            plan: String::new(),
            credits: cloud.client.last_credits(),
            problem: None,
            notice,
        };
        if let Some(l) = licence.filter(|_| status.mode != "unreachable") {
            match cloud.client.usage(&l) {
                Ok(u) => {
                    status.plan = u.plan;
                    status.credits = u.credits.or(status.credits);
                }
                Err(e) => status.problem = Some(e.to_string()),
            }
        }
        Ok(status)
    })
    .await
    .map_err(|e| e.to_string())?
}
