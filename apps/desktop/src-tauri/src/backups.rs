//! Scheduled database backups (Settings, Backups). The schedule, catch-up and retention live in
//! `fin_app::db_backup` and the shared `turtle-backup` crate; this file is the desktop side:
//! the commands the Backups page calls, the folder picker, and the background check that runs a
//! due backup (shortly after launch, which catches up one missed while the computer was off,
//! then every minute).
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use fin_app::App as Core;
use tauri::{AppHandle, Manager};
use turtle_backup::{BackupOverview, BackupSettings};

fn now() -> chrono::NaiveDateTime {
    chrono::Local::now().naive_local()
}

fn default_folder(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(fin_app::db_backup::default_folder(
        &app.path().app_data_dir().map_err(|e| e.to_string())?,
    ))
}

fn core(app: &AppHandle) -> std::sync::MutexGuard<'_, Core> {
    let state = app.state::<Mutex<Core>>();
    // Same as `lock` in lib.rs: a poisoned lock still holds good data.
    state.inner().lock().unwrap_or_else(|e| e.into_inner())
}

#[tauri::command]
pub fn backup_overview(app: AppHandle) -> Result<BackupOverview, String> {
    let folder = default_folder(&app)?;
    core(&app).backup_overview(&folder, now())
}

#[tauri::command]
pub fn set_backup_settings(app: AppHandle, settings: BackupSettings) -> Result<BackupOverview, String> {
    let folder = default_folder(&app)?;
    core(&app).set_backup_settings(settings, &folder, now())
}

/// Back up now. Copying a large database takes a moment, so it runs off the main thread.
#[tauri::command]
pub async fn back_up_now(app: AppHandle) -> Result<BackupOverview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let folder = default_folder(&app)?;
        let result = core(&app).back_up_now(&folder, now());
        if let Err(e) = &result {
            log::warn!(target: "backup", "Back up now failed: {e}");
        }
        result
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ask the person for a backup folder. Returns None when they cancel.
#[tauri::command]
pub async fn choose_backup_folder(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app.dialog().file().set_title("Choose a folder for Golden backups");
    if let Ok(dir) = app.path().document_dir() {
        dialog = dialog.set_directory(dir);
    }
    let Some(picked) = dialog.blocking_pick_folder() else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    Ok(Some(path.to_string_lossy().to_string()))
}

/// Show the backup folder in Finder or Explorer (made first if no backup has run yet).
#[tauri::command]
pub fn open_backup_folder(app: AppHandle) -> Result<(), String> {
    let default = default_folder(&app)?;
    let folder = core(&app).backup_settings()?.folder_or(&default);
    std::fs::create_dir_all(&folder).map_err(|e| format!("Couldn't open the backup folder: {e}"))?;
    crate::open_in_browser(&folder.to_string_lossy())
}

/// Check for a due backup 30 seconds after launch (so a backup missed while the computer was off
/// runs now, without slowing the start), then every minute.
pub fn start(app: &tauri::App) {
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(30));
        loop {
            check(&handle);
            std::thread::sleep(Duration::from_secs(60));
        }
    });
}

fn check(app: &AppHandle) {
    let Ok(folder) = default_folder(app) else {
        return;
    };
    let (was_failing, result) = {
        let core = core(app);
        let was_failing = core
            .backup_overview(&folder, now())
            .map(|o| o.status.last_error.is_some())
            .unwrap_or(false);
        (was_failing, core.run_due_backup(&folder, now()))
    };
    match result {
        None => {}
        Some(Ok(out)) => {
            log::info!(target: "backup", "Scheduled backup saved ({} bytes, {} old removed)", out.bytes, out.removed.len());
            // The last-backup line in Settings shows the new backup at once.
            crate::data_changes::emit(app, &["settings"]);
        }
        Some(Err(e)) => {
            log::warn!(target: "backup", "Scheduled backup failed: {e}");
            // Say so once when backups start failing, not on every hourly retry. The text is
            // generic: banners can show on a locked screen.
            if !was_failing {
                use tauri_plugin_notification::NotificationExt;
                let _ = app
                    .notification()
                    .builder()
                    .title("Golden")
                    .body("A scheduled backup didn't work. Open Settings, Backups to see why.")
                    .show();
            }
        }
    }
}
