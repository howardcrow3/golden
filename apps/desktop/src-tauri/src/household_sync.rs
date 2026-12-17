//! Couples household sync (Settings, Household): the commands the Household page calls, the
//! shared-folder picker, and the background sync that runs every few minutes once this
//! computer is in a household. The merge, sealing and pairing live in `fin_app::sync*`.
use std::sync::Mutex;
use std::time::Duration;

use fin_app::sync::SyncConflict;
use fin_app::sync_folder::FolderReport;
use fin_app::sync_pair::{HouseholdStatus, InviteInfo, Joined, PendingJoin};
use fin_app::App as Core;
use tauri::{AppHandle, Manager};

fn core(app: &AppHandle) -> std::sync::MutexGuard<'_, Core> {
    let state = app.state::<Mutex<Core>>();
    state.inner().lock().unwrap_or_else(|e| e.into_inner())
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

#[tauri::command]
pub fn household_status(app: AppHandle) -> Result<HouseholdStatus, String> {
    core(&app).sync_household_status()
}

/// Ask for the cloud folder both partners can see (iCloud Drive, Google Drive, Dropbox).
#[tauri::command]
pub async fn choose_household_folder(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Choose a folder your partner's computer can see too");
    if let Ok(dir) = app.path().home_dir() {
        dialog = dialog.set_directory(dir);
    }
    let Some(picked) = dialog.blocking_pick_folder() else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    Ok(Some(path.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn start_household(app: AppHandle, folder: String) -> Result<InviteInfo, String> {
    core(&app).sync_create_household(std::path::Path::new(&folder), today())
}

#[tauri::command]
pub fn new_household_invite(app: AppHandle) -> Result<InviteInfo, String> {
    core(&app).sync_new_invite(today())
}

#[tauri::command]
pub fn join_household(app: AppHandle, folder: String, code: String) -> Result<Joined, String> {
    core(&app).sync_join_household(std::path::Path::new(&folder), &code, today())
}

#[tauri::command]
pub fn household_pending(app: AppHandle) -> Result<Vec<PendingJoin>, String> {
    core(&app).sync_pending_joins()
}

#[tauri::command]
pub fn accept_household_partner(app: AppHandle, device: String) -> Result<(), String> {
    core(&app).sync_accept_join(&device)
}

#[tauri::command]
pub async fn household_sync_now(app: AppHandle) -> Result<Option<FolderReport>, String> {
    tauri::async_runtime::spawn_blocking(move || core(&app).sync_now(now_ms()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn household_conflicts(app: AppHandle) -> Result<Vec<SyncConflict>, String> {
    core(&app).sync_conflicts()
}

#[tauri::command]
pub fn settle_household_conflict(app: AppHandle, id: i64, use_lost: bool) -> Result<(), String> {
    core(&app).settle_sync_conflict(id, use_lost)
}

#[tauri::command]
pub fn set_account_visibility(app: AppHandle, account_id: i64, visibility: String) -> Result<(), String> {
    core(&app).set_account_visibility(account_id, &visibility)
}

#[tauri::command]
pub fn set_txn_private(app: AppHandle, id: i64, private: bool) -> Result<(), String> {
    core(&app).set_txn_private(id, private)
}

/// Sync with the household folder a minute after launch, then every three minutes.
pub fn start(app: &tauri::App) {
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(60));
        loop {
            let synced = core(&handle).sync_now(now_ms());
            // A partner's changes arrived: refresh every open screen.
            if let Ok(Some(r)) = &synced {
                if r.merge.applied > 0 || r.merge.conflicts > 0 {
                    crate::data_changes::emit(&handle, crate::data_changes::ALL);
                }
            }
            match synced {
                Ok(Some(r)) if !r.problems.is_empty() => {
                    log::warn!(target: "household", "Household sync: {} file(s) not merged", r.problems.len())
                }
                Err(e) => log::warn!(target: "household", "Household sync failed: {e}"),
                _ => {}
            }
            std::thread::sleep(Duration::from_secs(180));
        }
    });
}

#[tauri::command]
pub fn mine_yours_ours(app: AppHandle, from: String, to: String) -> Result<fin_app::mine_yours::MineYoursOurs, String> {
    core(&app).mine_yours_ours(&from, &to)
}

#[tauri::command]
pub fn set_owner_budget(app: AppHandle, owner: String, category: String, monthly_cents: Option<i64>) -> Result<(), String> {
    core(&app).set_owner_budget(&owner, &category, monthly_cents)
}

#[tauri::command]
pub fn leave_household(app: AppHandle) -> Result<(), String> {
    core(&app).sync_leave_household()
}

#[tauri::command]
pub fn remove_household_partner(app: AppHandle, device: String) -> Result<(), String> {
    core(&app).sync_remove_partner(&device)
}
