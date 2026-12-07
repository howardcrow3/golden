//! Settings, Assistants: turn assistant (MCP) access on or off, see what assistants read, and
//! set Golden up in Claude Desktop. The decisions and the config editing live in
//! `fin_app::mcp`; this file finds this copy's own path and reads or writes Claude's file.
use std::sync::Mutex;

use fin_app::mcp::{AssistantAccess, AssistantSetup};
use fin_app::App as Core;
use serde::Serialize;
use tauri::{AppHandle, Manager};

fn core(app: &AppHandle) -> std::sync::MutexGuard<'_, Core> {
    let state = app.state::<Mutex<Core>>();
    state.inner().lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantsPage {
    access: AssistantAccess,
    setup: AssistantSetup,
}

/// Folder names in %LOCALAPPDATA%\Packages (Windows), where the Store build of Claude Desktop
/// keeps its own copy of the settings file.
fn windows_packages() -> Vec<String> {
    if std::env::consts::OS != "windows" {
        return vec![];
    }
    let Ok(local) = std::env::var("LOCALAPPDATA") else {
        return vec![];
    };
    std::fs::read_dir(std::path::Path::new(&local).join("Packages"))
        .map(|rd| rd.flatten().filter_map(|e| e.file_name().into_string().ok()).collect())
        .unwrap_or_default()
}

fn claude_path() -> Option<std::path::PathBuf> {
    fin_app::mcp::claude_config_path_with(std::env::consts::OS, |k| std::env::var(k).ok(), &windows_packages())
}

fn setup() -> Result<AssistantSetup, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe.to_string_lossy().to_string();
    let path = claude_path();
    let text = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok());
    Ok(fin_app::mcp::assistant_setup(
        &exe,
        path.as_ref().map(|p| p.to_string_lossy().to_string()).as_deref(),
        text.as_deref(),
    ))
}

fn page(access: AssistantAccess) -> Result<AssistantsPage, String> {
    Ok(AssistantsPage { access, setup: setup()? })
}

#[tauri::command]
pub fn assistants_page(app: AppHandle) -> Result<AssistantsPage, String> {
    let access = core(&app).assistant_access()?;
    page(access)
}

#[tauri::command]
pub fn set_assistant_access(app: AppHandle, on: bool) -> Result<AssistantsPage, String> {
    let access = core(&app).set_assistant_access(on)?;
    page(access)
}

#[tauri::command]
pub fn clear_assistant_log(app: AppHandle) -> Result<AssistantsPage, String> {
    let access = core(&app).clear_assistant_log()?;
    page(access)
}

/// Add (or update) Golden in Claude Desktop's settings file, keeping everything else in it.
/// The old file is kept beside it as `claude_desktop_config.json.golden-backup`.
#[tauri::command]
pub fn add_to_claude_desktop(app: AppHandle) -> Result<AssistantsPage, String> {
    let path = claude_path().ok_or("Golden could not find where Claude Desktop keeps its settings.")?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let existing = std::fs::read_to_string(&path).ok();
    let updated = fin_app::mcp::add_to_claude_config(existing.as_deref(), &exe.to_string_lossy())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    }
    if let Some(old) = &existing {
        let backup = path.with_extension("json.golden-backup");
        std::fs::write(&backup, old).map_err(|e| format!("Could not keep a copy of the old settings: {e}"))?;
    }
    std::fs::write(&path, updated).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    log::info!(target: "assistants", "Added Golden to Claude Desktop settings");
    let access = core(&app).assistant_access()?;
    page(access)
}

#[tauri::command]
pub fn set_assistant_suggestions(app: AppHandle, on: bool) -> Result<AssistantsPage, String> {
    let access = {
        let c = core(&app);
        c.set_suggestions_allowed(on)?;
        c.assistant_access()?
    };
    page(access)
}

/// How many assistant suggestions wait for the person (for the banner).
#[tauri::command]
pub fn pending_suggestions(app: AppHandle) -> Result<usize, String> {
    Ok(core(&app).pending_proposals()?.len())
}

/// Approve or decline one suggestion. An approval that fails (the trial ended, the month was
/// closed, the transaction is gone) is recorded as failed and the reason returned.
#[tauri::command]
pub fn decide_suggestion(app: AppHandle, id: String, approve: bool) -> Result<AssistantsPage, String> {
    let access = {
        let mut c = core(&app);
        if approve {
            c.approve_proposal(&id)?;
        } else {
            c.decline_proposal(&id)?;
        }
        c.assistant_access()?
    };
    page(access)
}
