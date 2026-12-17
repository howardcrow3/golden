//! Where Golden's AI runs: on this computer, in Turtle AI cloud, or not at all.
//!
//! The choice is made once at first-run setup and kept in Settings, AI. In cloud mode each feature
//! has its own Local/Cloud switch. Cloud is never chosen for the person: it needs their consent,
//! saved the first time they pick it. Every cloud failure (credits used up, busy, paused, offline,
//! a licence problem) sends the work to the model on this computer instead, so a feature keeps
//! working, and a plain notice says what happened. When the month's credits are used up, the cloud
//! is not tried again until they reset.
//!
//! Before anything goes to the cloud, personal details can be kept out of it (on by default):
//! household first names become "Person A", "Person B" and back again in the reply, and email
//! addresses and phone or card numbers are replaced. The local model sees the prompt as before.
use crate::activity::{entry, ActivityLog, Run};
use crate::model::{Completer, Meter};
use crate::App;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub const MODE_KEY: &str = "ai_mode";
pub const CONSENT_KEY: &str = "ai_cloud_consent";
pub const MINIMIZE_KEY: &str = "ai_cloud_minimize";
const FEATURE_PREFIX: &str = "ai_feature_";

/// The features with their own Local/Cloud switch, and the model tasks each one runs.
pub const FEATURES: &[(&str, &[&str])] = &[
    ("assistant", &["ask_route", "whatif"]),
    ("categorize", &["categorize", "name_statement"]),
    ("explain", &["explain", "suggest_assumptions"]),
];

/// Which feature a task belongs to ("assistant" for anything unlisted).
pub fn feature_of(task: &str) -> &'static str {
    FEATURES
        .iter()
        .find(|(_, tasks)| tasks.contains(&task))
        .map(|(f, _)| *f)
        .unwrap_or("assistant")
}

/// The switch a feature starts with when cloud is first turned on (the mockup's defaults:
/// categorizing many transactions stays on this computer until the person moves it).
fn default_engine(feature: &str) -> &'static str {
    if feature == "categorize" {
        "local"
    } else {
        "cloud"
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FeatureEngine {
    pub feature: String,
    /// "local" or "cloud".
    pub engine: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiSettings {
    /// "" before the person has chosen, then "local", "cloud" or "off".
    pub mode: String,
    pub features: Vec<FeatureEngine>,
    /// The person agreed to send work to Turtle AI cloud (the date they did).
    pub consented: bool,
    /// Keep names, emails and phone numbers out of what goes to the cloud.
    pub minimize: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSettingsInput {
    pub mode: String,
    #[serde(default)]
    pub features: Vec<FeatureEngine>,
    /// True when the consent dialog was just accepted.
    #[serde(default)]
    pub consent: bool,
    pub minimize: Option<bool>,
}

/// What a cloud call used, for the usage log.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CloudUsage {
    /// The service's name for the model (`haiku`, `sonnet`), or empty.
    pub model: String,
    pub input_tokens: u32,
    pub output_tokens: u32,
    /// Estimated cost in millionths of a US dollar.
    pub cost_micros: Option<i64>,
}

/// A cloud answer as the router needs it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CloudReply {
    pub text: String,
    pub credits_spent: u32,
    pub credits_used: Option<u32>,
    pub credits_limit: Option<u32>,
    pub usage: CloudUsage,
}

/// Why the cloud didn't answer. `code` is one of OFFLINE, CREDITS, NO_PLAN, RATE, PAUSED,
/// LICENCE, TOO_LARGE, REFUSED.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CloudFailure {
    pub code: String,
    pub message: String,
    /// When credits come back (RFC 3339), for CREDITS.
    pub resets_at: Option<String>,
    /// Credits already spent on attempts before it failed (an answer that missed the schema).
    pub credits_spent: u32,
    /// What the attempts that did answer used (boxed: failures are passed around by value).
    pub usage: Box<CloudUsage>,
}

/// Turtle AI cloud, as the desktop shell provides it (HTTP, the install key and the service
/// contract live there and in `fin_ai::cloud`).
pub trait CloudBackend: Send + Sync {
    fn complete_task(
        &self,
        licence: &str,
        task: &str,
        prompt: &str,
    ) -> Result<CloudReply, CloudFailure>;
}

/// The last thing worth telling the person about the cloud, for the banners.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiNotice {
    /// "credits_low", "credits_used_up", "unreachable", "busy", "paused", "too_large",
    /// "bad_answer", "no_plan", "licence", "no_local".
    pub kind: String,
    pub message: String,
    pub resets_at: Option<String>,
}

#[derive(Default)]
struct RouterState {
    notice: Option<AiNotice>,
    /// Credits are used up until this moment (unix seconds); the cloud is skipped until then.
    paused_until: Option<i64>,
}

/// Shared between the router and the app, so settings screens can read what happened.
#[derive(Clone, Default)]
pub struct RouterShared {
    state: Arc<Mutex<RouterState>>,
    /// The household's first names, for keeping them out of cloud prompts.
    pub(crate) names: Arc<Mutex<Vec<String>>>,
    /// The licence the cloud signs in with.
    pub(crate) licence: Arc<Mutex<Option<String>>>,
}

impl RouterShared {
    pub fn notice(&self) -> Option<AiNotice> {
        self.state.lock().ok().and_then(|s| s.notice.clone())
    }
    fn set_notice(&self, n: Option<AiNotice>) {
        if let Ok(mut s) = self.state.lock() {
            s.notice = n;
        }
    }
    pub fn clear_notice(&self) {
        if let Ok(mut s) = self.state.lock() {
            s.notice = None;
            s.paused_until = None;
        }
    }
    fn paused(&self, now: i64) -> bool {
        self.state
            .lock()
            .ok()
            .and_then(|s| s.paused_until)
            .is_some_and(|until| now < until)
    }
    /// Skip the cloud until `resets_at` (any RFC 3339 form). Without a usable date, or one in
    /// the past, wait an hour before trying again.
    fn pause_until(&self, resets_at: Option<&str>, now: i64) {
        let until = resets_at
            .and_then(|r| chrono::DateTime::parse_from_rfc3339(r.trim()).ok())
            .map(|d| d.timestamp())
            .filter(|t| *t > now)
            .unwrap_or(now + 3600);
        if let Ok(mut s) = self.state.lock() {
            s.paused_until = Some(until);
        }
    }
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// "1 Dec" from an RFC 3339 time, for banners.
pub fn short_date(rfc3339: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(rfc3339)
        .map(|d| d.format("%-d %b").to_string())
        .unwrap_or_else(|_| "the start of next month".into())
}

/// "Person A" to "Person Z": none is the start of another, so they restore cleanly.
fn placeholder(i: usize) -> Option<String> {
    (b'A'..=b'Z')
        .nth(i)
        .map(|c| format!("Person {}", c as char))
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric()
}

/// Byte length of `name` matched case-insensitively at the start of `text`, compared character
/// by character on the original text (so lowercasing that changes lengths can't misalign it).
fn match_at(text: &str, name: &str) -> Option<usize> {
    let mut t = text.char_indices();
    for n in name.chars() {
        let (_, c) = t.next()?;
        if !c.to_lowercase().eq(n.to_lowercase()) {
            return None;
        }
    }
    Some(t.next().map(|(i, _)| i).unwrap_or(text.len()))
}

/// Replace whole-word mentions of `name`, in any case. Each exact spelling found ("Will", "will")
/// gets its own placeholder, recorded in `map`, so the reply is put back exactly as it was
/// written and labels the app checks still match.
fn replace_name(text: &str, name: &str, map: &mut Vec<(String, String)>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev: Option<char> = None;
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let c = rest.chars().next().unwrap_or(' ');
        let boundary_before = prev.is_none_or(|p| !is_word_char(p));
        if boundary_before {
            if let Some(len) = match_at(rest, name) {
                let after_ok = rest[len..].chars().next().is_none_or(|n| !is_word_char(n));
                if after_ok {
                    let found = &rest[..len];
                    let p = match map.iter().find(|(_, orig)| orig == found) {
                        Some((p, _)) => Some(p.clone()),
                        None => placeholder(map.len()).inspect(|p| {
                            map.push((p.clone(), found.to_string()));
                        }),
                    };
                    if let Some(p) = p {
                        out.push_str(&p);
                        prev = found.chars().last();
                        i += len;
                        continue;
                    }
                }
            }
        }
        out.push(c);
        prev = Some(c);
        i += c.len_utf8();
    }
    out
}

/// Email addresses become `[email]`.
fn mask_emails(text: &str) -> String {
    text.split_inclusive(char::is_whitespace)
        .map(|piece| {
            let word = piece.trim_end();
            let tail = &piece[word.len()..];
            let core = word.trim_matches(|c: char| "<>()[],;:\"'".contains(c));
            if let Some((local, domain)) = core.split_once('@') {
                if !local.is_empty() && domain.contains('.') && !domain.ends_with('.') {
                    return format!("{}{tail}", word.replace(core, "[email]"));
                }
            }
            piece.to_string()
        })
        .collect()
}

/// Phone numbers (10 or 11 digits written with `-`, `.`, spaces or brackets) and long digit runs
/// such as card numbers (12 or more, also written in groups as "4111 1111 1111 1111" or
/// "1234-5678-9012") become `[number]`. Money ("$120,000") and dates are left alone.
fn mask_numbers(text: &str) -> String {
    let text = crate::ai::mask_grouped_numbers(text, |_| "[number]".into());
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit()
            || (chars[i] == '(' || chars[i] == '+')
                && chars.get(i + 1).is_some_and(|c| c.is_ascii_digit())
        {
            let mut j = i;
            let mut digits = 0;
            let mut seps = 0;
            let mut run = 0;
            let mut longest_run = 0;
            while j < chars.len() {
                let c = chars[j];
                if c.is_ascii_digit() {
                    digits += 1;
                    run += 1;
                    longest_run = longest_run.max(run);
                } else if "-. ()+".contains(c)
                    && chars
                        .get(j + 1)
                        .is_some_and(|n| n.is_ascii_digit() || *n == '(')
                    || c == ')' && j > i
                {
                    seps += 1;
                    run = 0;
                } else {
                    break;
                }
                j += 1;
            }
            let phone = (10..=11).contains(&digits) && seps > 0;
            if phone || longest_run >= 12 {
                out.push_str("[number]");
                i = j;
                continue;
            }
            out.extend(&chars[i..j.max(i + 1)]);
            i = j.max(i + 1);
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// The prompt as it goes to the cloud with personal details kept out, plus the map to put the
/// names back in the reply. Each person's full name and first name are replaced (a surname on
/// its own may be part of an account name, so it is left).
pub fn minimize(prompt: &str, names: &[String]) -> (String, Vec<(String, String)>) {
    let mut text = mask_numbers(&mask_emails(prompt));
    let mut map = vec![];
    let mut forms: Vec<String> = vec![];
    for name in names.iter().map(|n| n.trim()) {
        let first = name.split_whitespace().next().unwrap_or("");
        for form in [name, first] {
            if form.chars().count() >= 2 && !forms.iter().any(|f| f.eq_ignore_ascii_case(form)) {
                forms.push(form.to_string());
            }
        }
    }
    // Longest first, so "Sam Lee" goes before "Sam".
    forms.sort_by_key(|f| std::cmp::Reverse(f.chars().count()));
    for form in &forms {
        text = replace_name(&text, form, &mut map);
    }
    (text, map)
}

/// Put names back into a cloud reply.
pub fn restore(reply: &str, map: &[(String, String)]) -> String {
    map.iter().fold(reply.to_string(), |t, (p, found)| {
        t.replace(p.as_str(), found)
    })
}

/// Above this much prompt text the service answers 413, so the cloud isn't asked at all.
pub const MAX_CLOUD_PROMPT_BYTES: usize = 60_000;

/// Sends each task to the engine its feature is set to, falling back to this computer.
pub struct Router {
    pub(crate) local: Option<Arc<dyn Completer + Sync>>,
    pub(crate) cloud: Arc<dyn CloudBackend>,
    /// Features set to cloud.
    pub(crate) cloud_features: Vec<String>,
    pub(crate) minimize: bool,
    pub(crate) shared: RouterShared,
    pub(crate) log: ActivityLog,
}

impl Router {
    fn record_cloud(
        &self,
        task: &str,
        prompt: &str,
        start: Instant,
        res: &Result<CloudReply, CloudFailure>,
    ) {
        let out = res
            .as_ref()
            .map(|r| r.text.clone())
            .map_err(|f| f.message.clone());
        let (usage, credits, code) = match res {
            Ok(r) => (&r.usage, r.credits_spent, None),
            Err(f) => (&*f.usage, f.credits_spent, Some(f.code.clone())),
        };
        let counted = usage.input_tokens > 0 || usage.output_tokens > 0;
        self.log.record(entry(Run {
            task,
            prompt,
            engine: "cloud",
            start,
            out: &out,
            meter: Meter {
                provider: crate::activity::PROVIDER_CLOUD.into(),
                model: usage.model.clone(),
                // A failure before any answer (offline, no credits) used no tokens.
                tokens: if counted || res.is_err() {
                    Some((usage.input_tokens, usage.output_tokens))
                } else {
                    None
                },
            },
            code,
            credits: Some(credits).filter(|c| *c > 0),
            cost_micros: usage.cost_micros,
        }));
    }

    fn try_cloud(&self, task: &str, prompt: &str) -> Option<Result<String, CloudFailure>> {
        if !self.cloud_features.iter().any(|f| f == feature_of(task)) {
            return None;
        }
        if self.shared.paused(unix_now()) {
            return None;
        }
        let licence = self.shared.licence.lock().ok().and_then(|l| l.clone());
        let Some(licence) = licence.as_deref().filter(|l| !l.trim().is_empty()) else {
            self.shared.set_notice(Some(AiNotice {
                kind: "licence".into(),
                message:
                    "Turtle AI cloud needs a Golden licence. Answered on this computer instead."
                        .into(),
                resets_at: None,
            }));
            return None;
        };
        let names = self
            .shared
            .names
            .lock()
            .map(|n| n.clone())
            .unwrap_or_default();
        let (sent, map) = if self.minimize {
            minimize(prompt, &names)
        } else {
            (prompt.to_string(), vec![])
        };
        if sent.len() > MAX_CLOUD_PROMPT_BYTES {
            return Some(Err(CloudFailure {
                code: "TOO_LARGE".into(),
                message: "That was too much to send to Turtle AI cloud.".into(),
                resets_at: None,
                credits_spent: 0,
                usage: Box::default(),
            }));
        }
        let start = Instant::now();
        let res = self.cloud.complete_task(licence, task, &sent);
        self.record_cloud(task, &sent, start, &res);
        Some(match res {
            Ok(r) => {
                let low = match (r.credits_used, r.credits_limit) {
                    (Some(u), Some(l)) if l > 0 && u64::from(u) * 5 >= u64::from(l) * 4 => Some(AiNotice {
                        kind: "credits_low".into(),
                        message: format!(
                            "You've used {} of {} cloud credits this month. AI switches to this computer when they run out.",
                            group(u),
                            group(l)
                        ),
                        resets_at: None,
                    }),
                    _ => None,
                };
                self.shared.set_notice(low);
                Ok(restore(&r.text, &map))
            }
            Err(f) => {
                if f.code == "CREDITS" {
                    self.shared.pause_until(f.resets_at.as_deref(), unix_now());
                }
                Err(f)
            }
        })
    }

    fn fallback_notice(&self, f: &CloudFailure, have_local: bool) -> AiNotice {
        let answered = if have_local {
            "Answered on this computer instead."
        } else {
            "The model on this computer isn't installed yet, so Golden used its built-in rules."
        };
        let (kind, message) = match f.code.as_str() {
            "CREDITS" => (
                "credits_used_up",
                format!(
                    "Cloud credits are used up until {}. {answered}",
                    f.resets_at.as_deref().map(short_date).unwrap_or_else(|| "next month".into())
                ),
            ),
            "NO_PLAN" => ("no_plan", format!("The free cloud credits are used up. Add Turtle AI to keep using the cloud. {answered}")),
            "LICENCE" => ("licence", format!("{} {answered}", f.message)),
            "RATE" => ("busy", format!("Turtle AI cloud is busy right now. {answered}")),
            "PAUSED" => ("paused", format!("Turtle AI cloud is paused or not answering right now. {answered}")),
            "TOO_LARGE" => ("too_large", format!("That was too much to send to Turtle AI cloud. {answered}")),
            "INVALID" => ("bad_answer", format!("Turtle AI cloud's answer didn't fit what Golden asked for. {answered}")),
            "OFFLINE" => ("unreachable", format!("Turtle AI cloud isn't reachable. {answered}")),
            _ => ("unreachable", format!("Turtle AI cloud couldn't answer ({}). {answered}", f.message.trim_end_matches('.'))),
        };
        AiNotice {
            kind: if have_local {
                kind.into()
            } else {
                "no_local".into()
            },
            message,
            resets_at: f.resets_at.clone(),
        }
    }

    fn local_task(&self, task: &str, prompt: &str) -> Result<String, String> {
        let Some(local) = &self.local else {
            return Err("No model is set up on this computer yet.".into());
        };
        let start = Instant::now();
        let (out, meter) = local.complete_task_metered(task, prompt);
        self.log.record(entry(Run {
            task,
            prompt,
            engine: "local",
            start,
            out: &out,
            meter,
            code: None,
            credits: None,
            cost_micros: None,
        }));
        out
    }
}

fn group(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

impl Completer for Router {
    fn complete(&self, prompt: &str) -> Result<String, String> {
        self.complete_task("whatif", prompt)
    }

    fn complete_task(&self, task: &str, prompt: &str) -> Result<String, String> {
        match self.try_cloud(task, prompt) {
            Some(Ok(text)) => Ok(text),
            Some(Err(f)) => {
                self.shared
                    .set_notice(Some(self.fallback_notice(&f, self.local.is_some())));
                self.local_task(task, prompt)
            }
            None => self.local_task(task, prompt),
        }
    }
}

impl App {
    fn setting(&self, key: &str) -> Result<String, String> {
        self.db
            .get_setting(key)
            .map(|v| v.unwrap_or_default())
            .map_err(|e| e.to_string())
    }

    pub fn ai_settings(&self) -> Result<AiSettings, String> {
        let mut mode = self.setting(MODE_KEY)?;
        // Someone who already runs a model here (the built-in one, or a local address saved
        // before this choice existed) has answered the question: keep AI on this computer and
        // don't show the first-run step.
        if mode.is_empty()
            && (self.embedded.is_some() || !self.setting("model_endpoint")?.trim().is_empty())
        {
            mode = "local".into();
        }
        let features = FEATURES
            .iter()
            .map(|(f, _)| {
                let saved = self.setting(&format!("{FEATURE_PREFIX}{f}"))?;
                Ok(FeatureEngine {
                    feature: f.to_string(),
                    engine: if saved == "local" || saved == "cloud" {
                        saved
                    } else {
                        default_engine(f).to_string()
                    },
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(AiSettings {
            mode,
            features,
            consented: !self.setting(CONSENT_KEY)?.is_empty(),
            minimize: self.setting(MINIMIZE_KEY)? != "0",
        })
    }

    /// Save where AI runs. Choosing cloud the first time needs `consent` (the dialog was accepted).
    pub fn set_ai_settings(&mut self, input: &AiSettingsInput) -> Result<AiSettings, String> {
        let mode = input.mode.trim();
        if !["local", "cloud", "off"].contains(&mode) {
            return Err("Choose on this computer, Turtle AI cloud, or no AI.".into());
        }
        let set = |k: &str, v: &str| self.db.set_setting(k, v).map_err(|e| e.to_string());
        if mode == "cloud" && self.setting(CONSENT_KEY)?.is_empty() {
            if !input.consent {
                return Err("Turning on Turtle AI cloud needs your OK first.".into());
            }
            set(CONSENT_KEY, &(self.clock)().format("%Y-%m-%d").to_string())?;
        }
        for fe in &input.features {
            if FEATURES.iter().any(|(f, _)| *f == fe.feature)
                && (fe.engine == "local" || fe.engine == "cloud")
            {
                set(&format!("{FEATURE_PREFIX}{}", fe.feature), &fe.engine)?;
            }
        }
        if let Some(m) = input.minimize {
            set(MINIMIZE_KEY, if m { "1" } else { "0" })?;
        }
        set(MODE_KEY, mode)?;
        self.ai_shared.clear_notice();
        self.refresh_interpreter();
        self.ai_settings()
    }

    /// Give the app Turtle AI cloud (the desktop shell does this at start).
    pub fn set_cloud_backend(&mut self, cloud: Option<Arc<dyn CloudBackend>>) {
        self.cloud = cloud;
        self.refresh_interpreter();
    }

    /// The last cloud notice (credits low or used up, unreachable, ...), if any.
    pub fn ai_notice(&self) -> Option<AiNotice> {
        self.ai_shared.notice()
    }

    /// The licence Turtle AI cloud signs in with.
    pub fn ai_licence(&self) -> Option<String> {
        self.license_token()
    }

    /// What the cloud router reads from the app: the household's first names (kept out of cloud
    /// prompts) and the licence it signs in with.
    pub(crate) fn refresh_ai_names(&self) {
        if let Ok(mut l) = self.ai_shared.licence.lock() {
            *l = self.license_token();
        }
        let names: Vec<String> = self
            .household()
            .map(|h| h.people.iter().map(|p| p.name.clone()).collect())
            .unwrap_or_default();
        if let Ok(mut n) = self.ai_shared.names.lock() {
            *n = names;
        }
    }

    /// Wrap the local model (or none) in the router the settings ask for. Returns what the AI
    /// helpers should use: `None` when AI is off or nothing can answer.
    pub(crate) fn route(
        &self,
        local: Option<Arc<dyn Completer + Sync>>,
    ) -> Option<Arc<dyn Completer + Sync>> {
        let s = self.ai_settings().ok()?;
        if s.mode == "off" {
            return None;
        }
        self.refresh_ai_names();
        match (&self.cloud, s.mode.as_str()) {
            (Some(cloud), "cloud") if s.consented => {
                let cloud_features = s
                    .features
                    .iter()
                    .filter(|f| f.engine == "cloud")
                    .map(|f| f.feature.clone())
                    .collect();
                Some(Arc::new(Router {
                    local: local.clone(),
                    cloud: cloud.clone(),
                    cloud_features,
                    minimize: s.minimize,
                    shared: self.ai_shared.clone(),
                    log: self.activity.clone(),
                }) as Arc<dyn Completer + Sync>)
            }
            _ => local.map(|inner| {
                Arc::new(crate::activity::Logged {
                    inner,
                    log: self.activity.clone(),
                }) as Arc<dyn Completer + Sync>
            }),
        }
    }
}

#[cfg(test)]
mod tests;
