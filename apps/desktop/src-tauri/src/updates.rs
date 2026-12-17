//! In-app updates. Golden asks its channel's feed (`<GOLDEN_UPDATE_URL>/<channel>/latest.json`)
//! whether a newer version exists: the moment it opens, every hour, when it is brought to the
//! front after a while, unless the person turned
//! automatic checks off, and whenever they press "Check for updates". An update is offered in a
//! banner and installed only when the person presses Install. The download is checked against
//! the updater public key built into the app before anything is replaced.
//!
//! The address and key are baked in by the release build (GOLDEN_UPDATE_URL and
//! GOLDEN_UPDATER_PUBKEY). Builds without them (local and pull-request builds) never check.
//! What is offered to whom (channel, staged rollout, pause) is decided in `fin_app::updates`.
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;

use fin_app::updates::{self as rules, UpdateSettings};
use fin_app::App as Core;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

const URL: Option<&str> = option_env!("GOLDEN_UPDATE_URL");
const PUBKEY: Option<&str> = option_env!("GOLDEN_UPDATER_PUBKEY");

/// The update found by the last check, kept until it is installed.
#[derive(Default)]
pub struct Found(Mutex<Option<Update>>);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
    pub date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub downloaded: u64,
    pub total: Option<u64>,
}

fn built_in() -> bool {
    rules::updates_built_in(URL, PUBKEY)
}

fn version(app: &AppHandle) -> String {
    app.package_info().version.to_string()
}

fn info(u: &Update) -> UpdateInfo {
    UpdateInfo {
        version: u.version.clone(),
        notes: u.body.clone().filter(|n| !n.trim().is_empty()),
        date: u.date.map(|d| d.to_string()),
    }
}

fn settings(app: &AppHandle) -> Result<UpdateSettings, String> {
    let state = app.state::<Mutex<Core>>();
    let core = state.lock().unwrap_or_else(|e| e.into_inner());
    core.update_settings(&version(app), built_in())
}

/// Ask the feed. `on_request` skips the staged rollout (but not a pause).
async fn check(app: &AppHandle, on_request: bool) -> Result<Option<UpdateInfo>, String> {
    let (Some(base), Some(key)) = (URL, PUBKEY) else {
        return Ok(None);
    };
    if !built_in() {
        return Ok(None);
    }
    let channel = rules::channel_for(&version(app));
    let feed = rules::feed_url(Some(base), channel).ok_or("No update address")?;
    let url = feed
        .parse()
        .map_err(|e| format!("Bad update address: {e}"))?;
    let updater = app
        .updater_builder()
        .pubkey(key)
        .endpoints(vec![url])
        .map_err(|e| e.to_string())?
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| e.to_string())?;
    let found = match updater.check().await {
        Ok(found) => found,
        // The address answered but has no feed yet (before the first release): up to date.
        Err(tauri_plugin_updater::Error::ReleaseNotFound) => None,
        Err(tauri_plugin_updater::Error::Reqwest(e)) => {
            log::warn!("update check could not reach the server: {e}");
            return Err(
                "Couldn't reach the update server. Check your internet connection and try again."
                    .into(),
            );
        }
        Err(e) => {
            log::warn!("update check failed: {e}");
            return Err(format!("Couldn't check for updates: {e}"));
        }
    };
    let found = match found {
        Some(u) => {
            let offered = if on_request {
                rules::offered_on_request(&u.raw_json)
            } else {
                let seed = {
                    let state = app.state::<Mutex<Core>>();
                    let core = state.lock().unwrap_or_else(|e| e.into_inner());
                    core.update_rollout_seed()?
                };
                rules::offered(&u.raw_json, &seed)
            };
            offered.then_some(u)
        }
        None => None,
    };
    let out = found.as_ref().map(info);
    if let Some(u) = &found {
        log::info!("update {} is available (now {})", u.version, version(app));
    }
    *app.state::<Found>()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = found;
    if let Some(i) = &out {
        let _ = app.emit("update-available", i.clone());
    }
    Ok(out)
}

/// Wakes the automatic-check thread when Golden's window comes to the front.
#[derive(Default)]
pub struct Nudge(Mutex<Option<Sender<()>>>);

/// Called when a Golden window gains focus: checks again if the last check is old enough.
pub fn focused(app: &AppHandle) {
    if let Some(n) = app.try_state::<Nudge>() {
        if let Some(tx) = n.0.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            let _ = tx.send(());
        }
    }
}

/// Starts the automatic checks: right when Golden opens, then every hour while it is open, a few
/// minutes after a check that failed, when the window comes back to the front after a while, and
/// soon after the computer wakes from sleep.
pub fn start(app: &tauri::App) {
    app.manage(Found::default());
    app.manage(Nudge::default());
    if !built_in() {
        return;
    }
    let (tx, rx) = mpsc::channel::<()>();
    *app.state::<Nudge>()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(tx);
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        let mut schedule = rules::CheckSchedule::default();
        // The first pass runs at once: the launch check.
        let mut woke = Ok(());
        loop {
            let now = std::time::SystemTime::now();
            let due = match woke {
                Ok(()) => schedule.due_on_focus(now),
                Err(_) => schedule.due(now),
            };
            if due && settings(&handle).map(|s| s.auto_check).unwrap_or(false) {
                let result = tauri::async_runtime::block_on(check(&handle, false));
                match &result {
                    Ok(found) => log::info!(
                        "automatic update check: {}",
                        found.as_ref().map_or("up to date".to_string(), |u| format!(
                            "{} available",
                            u.version
                        ))
                    ),
                    Err(e) => log::info!("automatic update check: {e}"),
                }
                schedule.record(now, result.is_ok());
            }
            woke = match rx.recv_timeout(Duration::from_secs(rules::TICK_MINUTES * 60)) {
                Ok(()) => {
                    // Focus events come in bursts; one check covers them all.
                    while rx.try_recv().is_ok() {}
                    Ok(())
                }
                Err(RecvTimeoutError::Timeout) => Err(()),
                Err(RecvTimeoutError::Disconnected) => return,
            };
        }
    });
}

#[tauri::command]
pub fn update_settings(app: AppHandle) -> Result<UpdateSettings, String> {
    settings(&app)
}

#[tauri::command]
pub fn set_update_auto_check(app: AppHandle, on: bool) -> Result<UpdateSettings, String> {
    {
        let state = app.state::<Mutex<Core>>();
        let core = state.lock().unwrap_or_else(|e| e.into_inner());
        core.set_update_auto_check(on)?;
    }
    settings(&app)
}

/// The update the last check found, if any (for the banner when a screen opens).
#[tauri::command]
pub fn pending_update(app: AppHandle) -> Option<UpdateInfo> {
    app.state::<Found>()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(info)
}

/// "Check for updates": asks now, whatever the automatic setting.
#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    if !built_in() {
        return Err("This copy of Golden was built without updates. Download the newest version from turtlebox.studio/golden.".into());
    }
    check(&app, true).await
}

/// Download, verify against the built-in key, install and restart. Progress is sent as
/// `update-progress` events.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let found = app
        .state::<Found>()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let Some(update) = found else {
        return Err("No update is waiting. Check for updates first.".into());
    };
    log::info!("installing update {}", update.version);
    let mut downloaded = 0u64;
    let progress = app.clone();
    let bytes = update
        .download(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = progress.emit("update-progress", Progress { downloaded, total });
            },
            || {},
        )
        .await
        .map_err(|e| {
            log::warn!("update download failed: {e}");
            format!("The update could not be downloaded: {e}")
        })?;
    update.install(bytes).map_err(|e| {
        log::warn!("update install failed: {e}");
        format!("The update could not be installed: {e}")
    })?;
    app.restart()
}
