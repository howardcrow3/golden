//! Anonymous usage statistics: counts which features are used (by the commands the screens run), and once a day
//! sends one summary to the High Turtle usage service. What is counted and sent, and why nothing in it identifies
//! anyone or holds financial data, is in `fin_license::usage`. Part of the terms (version
//! `fin_license::usage::TERMS_VERSION` or later); nothing is sent before the person accepts them.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use fin_license::usage::{self, State};
use tauri::Manager;

static STATE: Mutex<Option<State>> = Mutex::new(None);
static FILE: OnceLock<PathBuf> = OnceLock::new();

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    let path = FILE.get()?;
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let st = guard.get_or_insert_with(|| {
        let mut s: State = std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if s.first_day.is_none() {
            s.first_day = Some(usage::today_utc());
        }
        s
    });
    Some(f(st))
}

fn save() {
    let Some(path) = FILE.get() else { return };
    let snapshot = STATE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(s) = snapshot.and_then(|s| serde_json::to_vec(&s).ok()) {
        let _ = std::fs::write(path, s);
    }
}

/// Counts one screen command by name (called for every command, before it runs). In memory only; saved every
/// few minutes by the sender thread.
pub fn count(command: &str) {
    if let Some((id, signal)) = usage::command_feature(command) {
        with(|s| s.mark(id, signal, &usage::today_utc()));
    }
}

/// Starts saving and sending. Development builds count but never send.
pub fn start(app: &tauri::App, data_dir: &std::path::Path) {
    let _ = FILE.set(data_dir.join("usage.json"));
    with(|_| ());
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(90));
        let mut tick = 0u32;
        loop {
            save();
            if !cfg!(debug_assertions) && tick % 12 == 0 {
                send_if_due(&handle);
            }
            tick = tick.wrapping_add(1);
            std::thread::sleep(std::time::Duration::from_secs(300));
        }
    });
}

fn send_if_due(app: &tauri::AppHandle) {
    let today = usage::today_utc();
    // Our own computers send nothing (usage::our_machine, ~/.turtlebox-internal).
    if usage::our_machine() {
        return;
    }
    if with(|s| s.due(&today)) != Some(true) {
        return;
    }
    let (accepted, license) = {
        let state = app.state::<Mutex<fin_app::App>>();
        let core = state.lock().unwrap_or_else(|e| e.into_inner());
        let accepted = core.terms_acceptance().ok().flatten().map(|t| t.version);
        (accepted, core.license_status(crate::today()).ok())
    };
    // Nothing is sent until the person has accepted terms that include these statistics.
    if !usage::terms_cover_usage(accepted.as_deref()) {
        return;
    }
    let (lic, trial_day) = license.as_ref().map_or(("none", None), |l| {
        usage::license_of(&l.state, l.days_left, 14)
    });
    let mut settings = std::collections::BTreeMap::new();
    if let Some(l) = &license {
        settings.insert(
            "plaid".to_string(),
            if l.plaid_active { "on" } else { "off" }.to_string(),
        );
    }
    let version = app.package_info().version.to_string();
    let facts = usage::Facts {
        version: &version,
        os: if cfg!(target_os = "windows") {
            "windows"
        } else if cfg!(target_os = "macos") {
            "macos"
        } else {
            "linux"
        },
        os_version: None,
        arch: if cfg!(target_arch = "x86_64") {
            Some("x64")
        } else if cfg!(target_arch = "aarch64") {
            Some("arm64")
        } else {
            None
        },
        license: lic,
        trial_day,
        settings,
    };
    let Some(body) = with(|s| usage::summary(s, &facts, &today).to_string()) else {
        return;
    };
    let res = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .and_then(|c| {
            c.post(usage::USAGE_URL)
                .header("content-type", "application/json")
                .body(body)
                .send()
        });
    // 400: the service refused this summary's shape; drop it rather than send it again every day.
    let done = matches!(&res, Ok(r) if r.status().is_success() || r.status().as_u16() == 400);
    if done {
        with(|s| s.sent(&today));
        save();
    }
}
