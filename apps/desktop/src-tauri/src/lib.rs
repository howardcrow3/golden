//! Tauri shell: a thin command layer over the pure-Rust crates (all logic and tests live there).
use fin_app::budget::BudgetRow;
use fin_app::chat::{Change, WhatIfReply};
use fin_app::household::{AssumptionRow, Household};
use fin_app::licensing::LicenseStatus;
use fin_app::transactions::{CategoryUndo, Recategorized, TxnRow};
use fin_app::{AccountRow, App as Core, CategoryRow, ImportReport, PeriodRow};
use fin_app::keystore::{open_private, KeyStore};
use std::sync::Mutex;
use tauri::{Manager, State};

mod assistants;
mod backups;
mod bank;
mod data_changes;
mod deep_link;
mod feedback;
mod household_sync;
mod logos;
mod keychain;
mod recap_notice;
mod turtle_ai;
mod updates;
mod usage;

/// The database key lives in the macOS Keychain / Windows Credential Manager.
struct OsKeyStore;

impl KeyStore for OsKeyStore {
    fn get(&self) -> Result<Option<String>, String> {
        keychain::Service("app.golden.desktop").read("database-key")
    }
    fn set(&self, key: &str) -> Result<(), String> {
        use fin_app::keystore::NamedSecrets;
        keychain::Service("app.golden.desktop").set("database-key", key)
    }
}

type Shared<'a> = State<'a, Mutex<Core>>;

/// The app's data. A command that panicked while holding it poisons the lock; the data itself
/// is still fine (every change is a database write), so carry on rather than fail every
/// command after it until a restart.
fn lock<'a>(s: &'a Shared<'_>) -> Result<std::sync::MutexGuard<'a, Core>, String> {
    Ok(s.lock().unwrap_or_else(|e| e.into_inner()))
}

#[tauri::command]
async fn import_statement(app: tauri::AppHandle, bytes: Vec<u8>, account: String, kind: String) -> Result<ImportReport, String> {
    // Naming the statement may ask a model, so this runs off the main thread.
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let mut core = lock(&state)?;
        core.import_statement(&bytes, &account, &kind)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn import_file(app: tauri::AppHandle, name: String, bytes: Vec<u8>, account: String, kind: String) -> Result<ImportReport, String> {
    // Naming the statement may ask a model, so this runs off the main thread.
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let mut core = lock(&state)?;
        let r = core.import_file(&name, &bytes, &account, &kind)?;
        core.log_import("Added", &name, &r);
        Ok(r)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn csv_preview(state: Shared, bytes: Vec<u8>) -> Result<fin_app::csv_mapping::CsvPreview, String> {
    lock(&state)?.csv_preview(&bytes)
}

#[tauri::command]
async fn import_file_mapped(
    app: tauri::AppHandle,
    name: String,
    bytes: Vec<u8>,
    account: String,
    kind: String,
    pick: fin_app::csv_mapping::ColumnPick,
) -> Result<ImportReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let mut core = lock(&state)?;
        core.import_file_mapped(&name, &bytes, &account, &kind, &pick)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Import every new statement in a folder (OFX/QFX name their own account; CSV uses `account`).
#[tauri::command]
async fn import_folder(app: tauri::AppHandle, path: String, account: String, kind: String) -> Result<fin_app::folder::FolderReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let mut core = lock(&state)?;
        core.import_folder(std::path::Path::new(path.trim()), &account, &kind)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn watched_folder(state: Shared) -> Result<Option<fin_app::watch::Watch>, String> {
    lock(&state)?.watched_folder()
}

/// Start watching a folder; it is scanned once straight away.
#[tauri::command]
fn watch_folder(state: Shared, path: String, account: String, kind: String) -> Result<fin_app::watch::Watch, String> {
    let mut core = lock(&state)?;
    let w = core.watch_folder(&path, &account, &kind)?;
    core.scan_watched();
    Ok(w)
}

/// Whether to show, once, the tip that folders can be watched for statements.
#[tauri::command]
fn watch_tip_due(state: Shared) -> Result<bool, String> {
    lock(&state)?.watch_tip_due()
}

#[tauri::command]
fn watch_tip_shown(state: Shared) -> Result<(), String> {
    lock(&state)?.watch_tip_shown()
}

/// Every watched folder (such as Downloads) and how each is handled.
#[tauri::command]
fn watched_folders(state: Shared) -> Result<Vec<fin_app::watch::WatchedFolder>, String> {
    lock(&state)?.watched_folders()
}

/// Watch another folder; it is looked at straight away.
#[tauri::command]
async fn add_watched_folder(
    app: tauri::AppHandle,
    path: String,
    mode: fin_app::watch::WatchMode,
    only_financial: bool,
) -> Result<Vec<fin_app::watch::WatchedFolder>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let mut core = lock(&state)?;
        core.add_watched_folder(&path, mode, only_financial)?;
        core.scan_watched_folders();
        core.watched_folders()
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn update_watched_folder(state: Shared, folder: fin_app::watch::WatchedFolder) -> Result<Vec<fin_app::watch::WatchedFolder>, String> {
    lock(&state)?.update_watched_folder(&folder)
}

#[tauri::command]
fn remove_watched_folder(state: Shared, path: String) -> Result<Vec<fin_app::watch::WatchedFolder>, String> {
    lock(&state)?.remove_watched_folder(&path)
}

/// Look in every watched folder now.
#[tauri::command]
async fn scan_watched_folders(app: tauri::AppHandle) -> Result<Vec<fin_app::watch::WatchScan>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let mut core = lock(&state)?;
        Ok(core.scan_watched_folders())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ask the person for a folder to watch (or, with purpose "golden", for the Golden folder).
/// Returns None when they cancel.
#[tauri::command]
async fn choose_watch_folder(app: tauri::AppHandle, purpose: Option<String>) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let golden = purpose.as_deref() == Some("golden");
    let mut dialog = app.dialog().file().set_title(if golden {
        "Choose where Golden files your documents"
    } else {
        "Choose a folder for Golden to watch"
    });
    let start = if golden { app.path().document_dir() } else { app.path().download_dir() };
    if let Ok(dir) = start {
        dialog = dialog.set_directory(dir);
    }
    let Some(picked) = dialog.blocking_pick_folder() else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    Ok(Some(path.to_string_lossy().to_string()))
}

/// The person's Downloads folder, to suggest watching it.
#[tauri::command]
fn downloads_folder(app: tauri::AppHandle) -> Option<String> {
    app.path()
        .download_dir()
        .ok()
        .filter(|p| p.is_dir())
        .map(|p| p.to_string_lossy().to_string())
}

/// What was filed or imported lately, newest first.
#[tauri::command]
fn filing_log(state: Shared) -> Result<Vec<fin_app::filing_log::FilingEntry>, String> {
    lock(&state)?.filing_log()
}

/// Take an investment statement's import back out: the accounts it made, the lines it added,
/// and the values and holdings it set.
#[tauri::command]
fn accounts_review(state: Shared) -> Result<fin_app::account_review::AccountsReview, String> {
    lock(&state)?.accounts_review()
}

#[tauri::command]
fn reread_statements(state: Shared) -> Result<fin_app::account_review::RereadReport, String> {
    lock(&state)?.reread_statements()
}

#[tauri::command]
fn undo_statement_import(state: Shared, id: String) -> Result<bool, String> {
    lock(&state)?.undo_statement_import(&id)
}

/// File a document again under the company, account number and date the person entered.
#[tauri::command]
fn fix_filed_document(state: Shared, filed_as: String, fix: fin_app::corrections::DocFix) -> Result<fin_app::filing_log::FilingEntry, String> {
    lock(&state)?.fix_filed_document(&filed_as, &fix)
}

#[tauri::command]
fn statement_corrections(state: Shared) -> Result<Vec<fin_app::corrections::Correction>, String> {
    Ok(lock(&state)?.statement_corrections())
}

#[tauri::command]
fn forget_statement_correction(state: Shared, last4: String) -> Result<bool, String> {
    lock(&state)?.forget_statement_correction(&last4)
}

#[tauri::command]
fn clear_filing_log(state: Shared) -> Result<(), String> {
    lock(&state)?.clear_filing_log()
}

/// Open a filed document (a path inside the Golden folder, as filed) in its own app.
#[tauri::command]
fn open_filed_document(state: Shared, path: String) -> Result<(), String> {
    let file = lock(&state)?.filed_file(&path)?;
    open_in_browser(&file.to_string_lossy())
}

#[tauri::command]
fn receipt_folder(state: Shared) -> Result<Option<fin_app::receipt_watch::ReceiptFolder>, String> {
    lock(&state)?.receipt_folder()
}

/// Watch a folder for receipts; it is looked at straight away.
#[tauri::command]
async fn watch_receipts(app: tauri::AppHandle, path: String) -> Result<fin_app::receipt_watch::ReceiptScan, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let core = lock(&state)?;
        core.watch_receipts(&path)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn stop_watching_receipts(state: Shared) -> Result<(), String> {
    lock(&state)?.stop_watching_receipts()
}

#[tauri::command]
fn stop_watching(state: Shared) -> Result<(), String> {
    lock(&state)?.stop_watching()
}

/// Choose the statement library folder ("" goes back to the default); returns the folder now in use.
#[tauri::command]
fn set_library_folder(state: Shared, path: String) -> Result<String, String> {
    lock(&state)?.set_library_folder(&path)
}

#[tauri::command]
fn library_folder(state: Shared) -> Result<Option<String>, String> {
    Ok(lock(&state)?.library_root().map(|p| p.to_string_lossy().to_string()))
}

#[tauri::command]
fn transactions(state: Shared, from: String, to: String, only_uncategorized: bool) -> Result<Vec<TxnRow>, String> {
    lock(&state)?.transactions(&from, &to, only_uncategorized)
}

#[tauri::command]
fn all_transactions(state: Shared, from: String, to: String) -> Result<Vec<TxnRow>, String> {
    lock(&state)?.all_transactions(&from, &to)
}

#[tauri::command]
fn category_choices(state: Shared) -> Result<Vec<String>, String> {
    lock(&state)?.category_choices()
}

#[tauri::command]
fn set_category(state: Shared, id: i64, category: String, remember: bool) -> Result<Recategorized, String> {
    lock(&state)?.set_category(id, &category, remember)
}

#[tauri::command]
fn undo_category(state: Shared, undo: CategoryUndo) -> Result<(), String> {
    lock(&state)?.undo_category(&undo)
}

#[tauri::command]
fn set_note_tags(state: Shared, id: i64, note: String, tags: String) -> Result<(), String> {
    lock(&state)?.set_note_tags(id, &note, &tags)
}

#[tauri::command]
fn set_splits(
    state: Shared,
    id: i64,
    parts: Vec<fin_app::transactions::SplitPart>,
    remember: Option<bool>,
) -> Result<usize, String> {
    lock(&state)?.save_split(id, parts, remember.unwrap_or(false))
}

#[tauri::command]
fn smart_rules(state: Shared) -> Result<Vec<fin_app::smart_rules::SmartRuleRow>, String> {
    lock(&state)?.smart_rules()
}

#[tauri::command]
fn save_smart_rule(
    state: Shared,
    rule: fin_app::smart_rules::SmartRule,
) -> Result<fin_app::smart_rules::SmartRuleRow, String> {
    lock(&state)?.save_smart_rule(rule)
}

#[tauri::command]
fn delete_smart_rule(state: Shared, id: i64) -> Result<(), String> {
    lock(&state)?.delete_smart_rule(id)
}

#[tauri::command]
fn move_smart_rule(state: Shared, id: i64, up: bool) -> Result<(), String> {
    lock(&state)?.move_smart_rule(id, up)
}

#[tauri::command]
fn preview_smart_rule(
    state: Shared,
    rule: fin_app::smart_rules::SmartRule,
) -> Result<fin_app::smart_rules::RulePreview, String> {
    lock(&state)?.preview_smart_rule(&rule)
}

#[tauri::command]
fn apply_smart_rule(state: Shared, id: i64) -> Result<usize, String> {
    lock(&state)?.apply_smart_rule(id)
}

#[tauri::command]
fn set_merchant_name(state: Shared, id: i64, name: Option<String>) -> Result<(), String> {
    lock(&state)?.set_merchant_name(id, name.as_deref())
}

/// Move lines to Recently deleted (kept 30 days).
#[tauri::command]
fn delete_transactions(state: Shared, ids: Vec<i64>) -> Result<usize, String> {
    lock(&state)?.delete_transactions(&ids)
}

#[tauri::command]
fn recently_deleted(state: Shared) -> Result<Vec<fin_db::trash::TrashedTxn>, String> {
    lock(&state)?.recently_deleted()
}

#[tauri::command]
fn restore_transaction(state: Shared, id: i64) -> Result<(), String> {
    lock(&state)?.restore_transaction(id)
}

#[tauri::command]
fn dashboard_layout(state: Shared) -> Result<fin_app::dashboard::DashboardLayout, String> {
    lock(&state)?.dashboard_layout()
}

#[tauri::command]
fn save_dashboard_layout(
    state: Shared,
    layout: fin_app::dashboard::DashboardLayout,
) -> Result<fin_app::dashboard::DashboardLayout, String> {
    lock(&state)?.save_dashboard_layout(&layout)
}

#[tauri::command]
fn spending_pace(state: Shared, today: String) -> Result<fin_app::dashboard::SpendingPace, String> {
    lock(&state)?.spending_pace_str(&today)
}

#[tauri::command]
fn saved_views(state: Shared) -> Result<Vec<fin_app::saved_views::SavedView>, String> {
    lock(&state)?.saved_views()
}

#[tauri::command]
fn save_view(state: Shared, view: fin_app::saved_views::SavedView) -> Result<Vec<fin_app::saved_views::SavedView>, String> {
    lock(&state)?.save_view(view)
}

#[tauri::command]
fn delete_view(state: Shared, name: String) -> Result<Vec<fin_app::saved_views::SavedView>, String> {
    lock(&state)?.delete_view(&name)
}

#[tauri::command]
fn merchant_lookalikes(state: Shared) -> Result<Vec<fin_app::merchants::LookalikeGroup>, String> {
    lock(&state)?.merchant_lookalikes()
}

#[tauri::command]
fn merge_merchants(state: Shared, names: Vec<String>, into: String) -> Result<usize, String> {
    lock(&state)?.merge_merchants(&names, &into)
}

#[tauri::command]
fn dismiss_lookalike(state: Shared, key: String) -> Result<(), String> {
    lock(&state)?.dismiss_lookalike(&key)
}

/// Every change to one line, newest first.
#[tauri::command]
fn transaction_history(state: Shared, id: i64) -> Result<Vec<fin_app::txn_history::HistoryEntry>, String> {
    lock(&state)?.transaction_history(id)
}

#[tauri::command]
fn undo_history(state: Shared, entry: i64) -> Result<(), String> {
    lock(&state)?.undo_history(entry)
}

#[tauri::command]
fn set_hidden(state: Shared, id: i64, hidden: bool) -> Result<(), String> {
    lock(&state)?.set_hidden(id, hidden)
}

/// Write a CSV of the transactions between two dates into the Exports folder and return its path.
#[tauri::command]
fn export_transactions(
    app: tauri::AppHandle,
    state: Shared,
    from: String,
    to: String,
    side: Option<String>,
) -> Result<String, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("Exports");
    let path = lock(&state)?.export_side_transactions(&dir, &from, &to, side.as_deref())?;
    Ok(path.to_string_lossy().to_string())
}

/// Write an Excel workbook of the transactions between two dates into the Exports folder.
#[tauri::command]
fn export_transactions_xlsx(
    app: tauri::AppHandle,
    state: Shared,
    from: String,
    to: String,
    side: Option<String>,
) -> Result<String, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("Exports");
    let path = lock(&state)?.export_side_transactions_xlsx(&dir, &from, &to, side.as_deref())?;
    Ok(path.to_string_lossy().to_string())
}

/// Ask where to save the household workbook, then write it there. Nothing is written anywhere
/// else, and nothing leaves the computer. Returns the saved path, or None when the person
/// cancels.
#[tauri::command]
async fn export_household_workbook(
    app: tauri::AppHandle,
    state: Shared<'_>,
    from: String,
    to: String,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let name = fin_app::workbook::workbook_file_name(today());
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Save household workbook")
        .set_file_name(&name)
        .add_filter("Excel workbook", &["xlsx"]);
    if let Ok(dir) = app.path().document_dir() {
        dialog = dialog.set_directory(dir);
    }
    let Some(picked) = dialog.blocking_save_file() else {
        return Ok(None);
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    let prep = lock(&state)?.prepare_workbook(&from, &to)?;
    let saved = tauri::async_runtime::spawn_blocking(move || fin_app::App::save_workbook(prep, &path))
        .await
        .map_err(|e| e.to_string())??;
    Ok(Some(saved.to_string_lossy().to_string()))
}

/// Write a full JSON copy of everything the person has entered into the Exports folder.
#[tauri::command]
async fn export_backup(app: tauri::AppHandle) -> Result<String, String> {
    // A backup carries every vault file, so this runs off the main thread.
    tauri::async_runtime::spawn_blocking(move || {
        let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("Exports");
        let state = app.state::<Mutex<Core>>();
        let path = lock(&state)?.export_backup(&dir)?;
        Ok(path.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Save a report, table or data file the screen built into the Exports folder.
#[tauri::command]
fn save_report(app: tauri::AppHandle, stem: String, kind: String, content: String) -> Result<String, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("Exports");
    let path = fin_app::report::save_report(&dir, &stem, &kind, &content)?;
    Ok(path.to_string_lossy().to_string())
}

/// Lay out a report as a PDF and save it into the Exports folder.
#[tauri::command]
fn save_pdf_report(app: tauri::AppHandle, stem: String, doc: fin_app::pdf_report::PdfDoc) -> Result<String, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("Exports");
    let path = fin_app::pdf_report::save_pdf(&dir, &stem, &doc)?;
    Ok(path.to_string_lossy().to_string())
}

/// Merge a Golden backup file (as bytes) into this database.
#[tauri::command]
async fn restore_backup(app: tauri::AppHandle, bytes: Vec<u8>) -> Result<fin_app::backup::RestoreReport, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let text = String::from_utf8(bytes).map_err(|_| "That file isn't a Golden backup.".to_string())?;
        let state = app.state::<Mutex<Core>>();
        let mut core = lock(&state)?;
        core.restore_backup(&text)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// What Golden costs, plus the Paddle price IDs this build was given (see the signing guide).
#[tauri::command]
fn pricing() -> fin_license::pricing::PricingInfo {
    fin_license::pricing::PricingInfo::from_ids(
        option_env!("GOLDEN_PRICE_ID"),
        option_env!("GOLDEN_PLAID_PRICE_ID"),
        option_env!("GOLDEN_CHECKOUT_URL"),
    )
}

/// Open the hosted checkout page for "core" or "plaid" in the person's browser. The link is
/// rebuilt here from the build's configuration and validated (https only), never taken from the UI.
#[tauri::command]
fn open_checkout(plan: String) -> Result<(), String> {
    let info = pricing();
    let url = match plan.as_str() {
        "core" => info.core_checkout_url,
        "plaid" => info.plaid_checkout_url,
        _ => return Err("Unknown purchase option.".into()),
    }
    .ok_or("Purchasing isn't open yet.")?;
    open_in_browser(&url)
}

fn open_in_browser(url: &str) -> Result<(), String> {
    use std::process::Command;
    #[cfg(target_os = "macos")]
    let mut cmd = Command::new("open");
    #[cfg(target_os = "windows")]
    let mut cmd = Command::new("explorer");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let mut cmd = Command::new("xdg-open");
    cmd.arg(url).spawn().map(|_| ()).map_err(|e| format!("Couldn't open your browser: {e}"))
}

#[tauri::command]
fn license_status(state: Shared) -> Result<LicenseStatus, String> {
    lock(&state)?.license_status(today())
}

#[tauri::command]
fn terms_acceptance(state: Shared) -> Result<Option<fin_app::terms::TermsAcceptance>, String> {
    lock(&state)?.terms_acceptance()
}

#[tauri::command]
fn accept_terms(state: Shared, version: String) -> Result<fin_app::terms::TermsAcceptance, String> {
    lock(&state)?.accept_terms(&version)
}

#[tauri::command]
fn activate_license(state: Shared, token: String) -> Result<LicenseStatus, String> {
    lock(&state)?.activate_license(&token, today())
}

/// Wrap the command handler so every command the screens run leaves a line in the log: the
/// command's name only, never its arguments, which can hold financial data.
fn logged<R: tauri::Runtime>(
    inner: impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static,
) -> impl Fn(tauri::ipc::Invoke<R>) -> bool + Send + Sync + 'static {
    move |invoke| {
        let cmd = invoke.message.command();
        if cmd != "client_log" {
            log::info!(target: "cmd", "{cmd}");
        }
        usage::count(cmd);
        inner(invoke)
    }
}

/// A line from the screens: a failed command, an uncaught error or a crash in the page.
#[tauri::command]
fn client_log(level: String, source: String, message: String) {
    fin_log::from_ui(&level, &source, &message);
}

/// Where the log files are kept, for the About page.
#[tauri::command]
fn log_folder() -> Option<String> {
    fin_log::dir().map(|d| d.display().to_string())
}

/// The newest log lines (already scrubbed of amounts and numbers), for "Copy log".
#[tauri::command]
fn log_tail(lines: usize) -> String {
    fin_log::tail(lines.clamp(1, 2000))
}

/// Write why Golden could not start to `Golden-startup-error.txt` in the home folder.
fn write_startup_note(message: &str) {
    log::error!("{message}");
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    if let Some(home) = home {
        let path = std::path::Path::new(&home).join("Golden-startup-error.txt");
        let _ = std::fs::write(path, format!("{message}\n"));
    }
    eprintln!("{message}");
}

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

/// The seller's public key, bundled at build time. Empty until the first key is generated.
fn bundled_public_key() -> Option<fin_license::VerifyingKey> {
    fin_license::parse_public_key(include_str!("../license_public_key.txt")).ok()
}

#[tauri::command]
fn household(state: Shared) -> Result<Household, String> {
    lock(&state)?.viewed_household()
}

#[tauri::command]
fn save_household(state: Shared, household: Household, loaded: Option<Household>) -> Result<(), String> {
    // `loaded` is the household as the screen read it: only what the screen changed is saved,
    // so an older copy never overwrites newer details (such as a birth date typed elsewhere).
    lock(&state)?.save_household_edit(&household, loaded.as_ref())
}

/// The student loans in the plan being viewed, each with its schedule and every plan side by side.
#[tauri::command]
fn student_loans_view(state: Shared) -> Result<Vec<fin_app::student_loans::LoanView>, String> {
    lock(&state)?.student_loans_view()
}

/// Student loans on the balance sheet that the plan doesn't have yet.
#[tauri::command]
fn student_loan_candidates(
    state: Shared,
) -> Result<Vec<fin_app::student_loans::LoanCandidate>, String> {
    lock(&state)?.student_loan_candidates()
}

/// The family timeline: when each person reaches retirement, Social Security, Medicare and
/// required withdrawals, and when each child reaches school and college.
#[tauri::command]
fn family_timeline(state: Shared) -> Result<Vec<fin_app::family::LifeEvent>, String> {
    // The plan being viewed: an alternate can retire earlier or count a partner's death.
    let h = lock(&state)?.viewed_household()?;
    Ok(fin_app::family::timeline(&h, today()))
}

/// The estate report for the plan being viewed, in a year (the plan's last year when None).
#[tauri::command]
fn estate_report(state: Shared, year: Option<i32>) -> Result<fin_app::estate::EstateView, String> {
    lock(&state)?.estate_report(year, today())
}

/// Save heirs and giving into the plan being viewed.
#[tauri::command]
fn save_estate(state: Shared, settings: fin_app::estate::EstateRow) -> Result<(), String> {
    lock(&state)?.save_estate(&settings)
}

/// The Surviving partner view: the plan with both partners and with each one dying.
#[tauri::command]
fn survivor_outlook(state: Shared) -> Result<fin_app::survivor::SurvivorOutlook, String> {
    lock(&state)?.survivor_outlook()
}

/// Save the surviving-partner settings in the plan being viewed (None goes back to defaults).
#[tauri::command]
fn save_survivor(
    state: Shared,
    row: Option<fin_app::household::SurvivorRow>,
) -> Result<fin_app::survivor::SurvivorOutlook, String> {
    lock(&state)?.save_survivor(row)
}

#[tauri::command]
fn set_pick(state: Shared, key: String, label: String) -> Result<Household, String> {
    lock(&state)?.set_pick(&key, &label)
}

#[tauri::command]
fn assumptions(state: Shared) -> Result<Vec<AssumptionRow>, String> {
    lock(&state)?.assumptions()
}

/// Run the saved household through the plan. The lock is released before the CPU-heavy part.
#[tauri::command]
async fn run_plan(state: Shared<'_>, runs: usize) -> Result<QuickPlanResult, String> {
    let (plan, picks) = lock(&state)?.plan(today())?;
    tauri::async_runtime::spawn_blocking(move || quickplan::run_plan(&plan, &picks, runs))
        .await
        .map_err(|e| e.to_string())?
}

/// Every simulated future of the plan being viewed, for the Simulated futures screen.
#[tauri::command]
async fn simulated_futures(
    state: Shared<'_>,
    runs: Option<usize>,
    seed: Option<u64>,
) -> Result<fin_app::futures::SimulatedFutures, String> {
    let input = lock(&state)?.futures_input(today())?;
    tauri::async_runtime::spawn_blocking(move || fin_app::futures::explore(&input, runs, seed))
        .await
        .map_err(|e| e.to_string())?
}

/// One simulated future (by run number), year by year, with why it went the way it did.
#[tauri::command]
async fn simulated_future(
    state: Shared<'_>,
    runs: Option<usize>,
    seed: Option<u64>,
    trial: usize,
) -> Result<fin_plan::futures::FutureDetail, String> {
    let input = lock(&state)?.futures_input(today())?;
    tauri::async_runtime::spawn_blocking(move || {
        fin_app::futures::detail(&input, runs, seed, trial)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Your real savings against the plan's path from a start date (Plan vs actual).
#[tauri::command]
fn plan_vs_actual(state: Shared) -> Result<fin_app::plan_vs_actual::PlanVsActual, String> {
    lock(&state)?.plan_vs_actual()
}

/// Save Plan vs actual's start date and inflation (empty for the defaults).
#[tauri::command]
fn save_plan_vs_actual(
    state: Shared,
    settings: fin_app::plan_vs_actual::PlanVsActualSettings,
) -> Result<(), String> {
    lock(&state)?.save_plan_vs_actual_settings(&settings)
}

/// The saved plan in one sentence, for the top of Overview.
#[tauri::command]
async fn plan_summary(state: Shared<'_>) -> Result<fin_app::plan_summary::PlanSummary, String> {
    let (h, plan, picks, example) = {
        let app = lock(&state)?;
        let (plan, picks) = app.plan(today())?;
        (app.viewed_household()?, plan, picks, app.plan_needs_setup()?)
    };
    tauri::async_runtime::spawn_blocking(move || {
        let r = quickplan::run_plan(&plan, &picks, fin_app::plan_summary::SUMMARY_RUNS)?;
        fin_app::plan_summary::summarize(&h, &r, today(), example)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Whether the person has saved their own household (rather than seeing the example).
#[tauri::command]
fn household_is_saved(state: Shared) -> Result<bool, String> {
    lock(&state)?.household_is_saved()
}

/// True until the person has entered a plan with some money in it: plan screens ask for it.
#[tauri::command]
fn plan_needs_setup(state: Shared) -> Result<bool, String> {
    lock(&state)?.plan_needs_setup()
}

/// What Golden already knows (balances by bucket, spending from statements) for the setup interview.
#[tauri::command]
fn interview_prefill(state: Shared) -> Result<fin_app::interview::Prefill, String> {
    lock(&state)?.interview_prefill()
}

/// Run an unsaved household, for the live result in the setup interview. Nothing is saved.
#[tauri::command]
async fn preview_household(
    state: Shared<'_>,
    household: fin_app::household::Household,
    runs: usize,
) -> Result<QuickPlanResult, String> {
    let (plan, picks) = lock(&state)?.preview_household(&household)?;
    let runs = runs.clamp(50, 1000);
    tauri::async_runtime::spawn_blocking(move || quickplan::run_plan(&plan, &picks, runs))
        .await
        .map_err(|e| e.to_string())?
}

/// The most the saved household can spend a year while the plan works in `target` of the trials.
#[tauri::command]
async fn safe_spend(
    state: Shared<'_>,
    target: f64,
) -> Result<quickplan::SafeSpendResult, String> {
    let (plan, picks) = lock(&state)?.plan(today())?;
    tauri::async_runtime::spawn_blocking(move || quickplan::safe_spend(&plan, &picks, target))
        .await
        .map_err(|e| e.to_string())?
}

/// Compare Roth conversion strategies for the saved household.
#[tauri::command]
async fn roth_explore(
    state: Shared<'_>,
    until_age: i32,
) -> Result<Vec<quickplan::RothRow>, String> {
    let (plan, picks) = lock(&state)?.plan(today())?;
    tauri::async_runtime::spawn_blocking(move || quickplan::roth_explore(&plan, &picks, until_age))
        .await
        .map_err(|e| e.to_string())?
}

/// Every withdrawal order with every Roth conversion strategy, best first.
#[tauri::command]
async fn tax_plan_search(state: Shared<'_>, until_age: i32) -> Result<quickplan::TaxPlanSearch, String> {
    let (plan, picks) = lock(&state)?.plan(today())?;
    tauri::async_runtime::spawn_blocking(move || quickplan::tax_plan_search(&plan, &picks, until_age))
        .await
        .map_err(|e| e.to_string())?
}

/// Compare Social Security claiming ages 62 to 70 for the saved household.
#[tauri::command]
async fn ss_explore(state: Shared<'_>) -> Result<quickplan::SsExplore, String> {
    let (plan, picks) = lock(&state)?.plan(today())?;
    tauri::async_runtime::spawn_blocking(move || quickplan::ss_explore(&plan, &picks))
        .await
        .map_err(|e| e.to_string())?
}

/// Replay the saved household's plan through every start year in US market history.
#[tauri::command]
async fn backtest(state: Shared<'_>, stock_share: f64) -> Result<quickplan::BacktestResult, String> {
    let (plan, picks) = lock(&state)?.plan(today())?;
    tauri::async_runtime::spawn_blocking(move || quickplan::backtest(&plan, &picks, stock_share))
        .await
        .map_err(|e| e.to_string())?
}

/// The saved household's plan through a crash at retirement, a lost decade and other bad stretches.
#[tauri::command]
async fn stress_test(state: Shared<'_>) -> Result<fin_plan::stress::StressResult, String> {
    let (plan, picks) = lock(&state)?.plan(today())?;
    tauri::async_runtime::spawn_blocking(move || fin_plan::stress::run(&plan, &picks))
        .await
        .map_err(|e| e.to_string())?
}

/// The same replay for several stock/bond mixes, for a side-by-side table.
#[tauri::command]
async fn backtest_compare(state: Shared<'_>, shares: Vec<f64>) -> Result<Vec<quickplan::MixRow>, String> {
    let (plan, picks) = lock(&state)?.plan(today())?;
    tauri::async_runtime::spawn_blocking(move || quickplan::compare_mixes(&plan, &picks, &shares))
        .await
        .map_err(|e| e.to_string())?
}

/// Monte Carlo that redraws blocks of historical returns, for the saved household.
#[tauri::command]
async fn bootstrap(
    state: Shared<'_>,
    stock_share: f64,
    block_years: usize,
    runs: usize,
) -> Result<quickplan::BootstrapResult, String> {
    let (plan, picks) = lock(&state)?.plan(today())?;
    tauri::async_runtime::spawn_blocking(move || {
        quickplan::bootstrap(&plan, &picks, stock_share, block_years, runs)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The earliest retirement age at which the saved household's plan works in `target` of trials.
#[tauri::command]
async fn retire_when(
    state: Shared<'_>,
    target: f64,
) -> Result<fin_app::retire_when::RetireWhen, String> {
    let household = lock(&state)?.viewed_household()?;
    tauri::async_runtime::spawn_blocking(move || {
        fin_app::retire_when::scan(&household, today(), target, 200)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The glide path screen: the plan with a fixed mix and with the glide path (`glide` previews
/// an unsaved edit).
#[tauri::command]
async fn glide_path(
    state: Shared<'_>,
    glide: Option<fin_app::household::GlideRow>,
) -> Result<fin_app::plan_extras::GlideView, String> {
    let (h, example) = {
        let app = lock(&state)?;
        (app.viewed_household()?, app.plan_needs_setup()?)
    };
    tauri::async_runtime::spawn_blocking(move || {
        fin_app::plan_extras::glide_view(&h, glide, today(), example)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn save_glide_path(
    state: Shared<'_>,
    glide: Option<fin_app::household::GlideRow>,
) -> Result<(), String> {
    lock(&state)?.save_glide_path(glide)
}

/// The tax-law what-if: the plan under today's law and under a change (`law` previews an edit).
#[tauri::command]
async fn tax_law(
    state: Shared<'_>,
    law: Option<fin_app::household::TaxLawRow>,
) -> Result<fin_app::plan_extras::TaxLawView, String> {
    let (h, example) = {
        let app = lock(&state)?;
        (app.viewed_household()?, app.plan_needs_setup()?)
    };
    tauri::async_runtime::spawn_blocking(move || {
        fin_app::plan_extras::tax_law_view(&h, law, today(), example)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn save_tax_law(state: Shared<'_>, law: Option<fin_app::household::TaxLawRow>) -> Result<(), String> {
    lock(&state)?.save_tax_law(law)
}

/// Rent or buy: net worth after some years each way.
#[tauri::command]
fn rent_vs_buy(req: fin_plan::rentbuy::Request) -> Result<fin_plan::rentbuy::Outcome, String> {
    fin_plan::rentbuy::run(&req)
}

/// Room to realize gains at a 0% rate, and the distance to the ACA subsidy cliff.
#[tauri::command]
fn harvest_plan(
    filing: fin_plan::tax::FilingStatus,
    income_cents: i64,
    gains_cents: i64,
    household_size: i64,
) -> Result<fin_plan::harvest::HarvestPlan, String> {
    fin_plan::harvest::plan_cents(filing, income_cents, gains_cents, household_size)
}

/// What an RSU vest is worth and how many shares are sold to cover tax.
#[tauri::command]
fn rsu_vest(
    shares: u64,
    price_cents: i64,
    federal_rate: f64,
    other_rate: f64,
) -> Result<fin_plan::equity::VestResult, String> {
    fin_plan::equity::rsu_vest_cents(shares, price_cents, federal_rate, other_rate)
}

/// Shares bought, and the day-one gain, for one ESPP purchase.
#[tauri::command]
fn espp_purchase(
    contributions_cents: i64,
    offering_cents: i64,
    purchase_cents: i64,
    discount: f64,
    lookback: bool,
) -> Result<fin_plan::equity::EsppResult, String> {
    fin_plan::equity::espp_purchase_cents(contributions_cents, offering_cents, purchase_cents, discount, lookback)
}

#[tauri::command]
fn holdings(state: Shared) -> Result<Vec<fin_plan::investments::Holding>, String> {
    lock(&state)?.holdings()
}

#[tauri::command]
fn parse_holdings(state: Shared, text: String) -> Result<Vec<fin_plan::investments::Holding>, String> {
    lock(&state)?.parse_holdings(&text)
}

#[tauri::command]
fn save_holdings(state: Shared, holdings: Vec<fin_plan::investments::Holding>) -> Result<(), String> {
    lock(&state)?.save_holdings(&holdings)
}

#[tauri::command]
fn investment_checkup(
    state: Shared,
    risk: fin_plan::investments::Risk,
) -> Result<fin_plan::investments::Checkup, String> {
    lock(&state)?.investment_checkup(risk)
}

/// The saved plan as the text of a plan file, for the screen to save or send.
#[tauri::command]
fn export_plan_file(state: Shared) -> Result<String, String> {
    lock(&state)?.export_plan_file()
}

/// Replace the saved plan with the contents of a plan file.
#[tauri::command]
fn import_plan_file(state: Shared, text: String) -> Result<fin_app::planfile::Imported, String> {
    lock(&state)?.import_plan_file(&text)
}

/// Put a file in the encrypted document vault.
#[tauri::command]
async fn vault_add(app: tauri::AppHandle, name: String, bytes: Vec<u8>) -> Result<fin_app::vault::DocumentRow, String> {
    // Reading a PDF or a scan (text recognition) can take a while, so this runs off the main thread.
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let core = lock(&state)?;
        core.vault_add(&name, &bytes)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn vault_list(state: Shared, query: String) -> Result<Vec<fin_app::vault::DocumentRow>, String> {
    lock(&state)?.vault_list(&query)
}

/// Read the vault's documents that have no text again, with the system's text recognition.
#[tauri::command]
async fn vault_read_again(app: tauri::AppHandle) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let core = lock(&state)?;
        core.vault_read_again()
    })
    .await
    .map_err(|e| e.to_string())?
}

/// File a scanned or downloaded document: vault, full name, Golden folder, and its data in.
#[tauri::command]
async fn file_document(app: tauri::AppHandle, name: String, bytes: Vec<u8>) -> Result<Vec<fin_app::inbox::FiledDoc>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let mut core = lock(&state)?;
        let filed = core.file_documents(&name, &bytes)?;
        core.log_filing("Added", &filed, &[]);
        Ok(filed)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// File pages taken with the camera as one PDF scan.
#[tauri::command]
async fn file_scan(app: tauri::AppHandle, pages: Vec<Vec<u8>>, stamp: String) -> Result<Vec<fin_app::inbox::FiledDoc>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let mut core = lock(&state)?;
        let filed = core.file_scan(&pages, &stamp)?;
        core.log_filing("Camera", &filed, &[]);
        Ok(filed)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Scanners on the network, and on Windows the ones plugged into this PC.
#[tauri::command]
async fn list_scanners() -> Result<Vec<fin_scanner::Scanner>, String> {
    tauri::async_runtime::spawn_blocking(|| fin_scanner::list_scanners(3000))
        .await
        .map_err(|e| e.to_string())
}

/// What a scan from a scanner brought in.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ScanResult {
    filed: Vec<fin_app::inbox::FiledDoc>,
    pages: usize,
    /// Why the scanner stopped early (a jam), when it did.
    stopped: Option<String>,
}

/// Scan from a scanner, then file what came out: a stack of bills and statements is cut into
/// one document each. The scanner runs without holding up the rest of the app.
#[tauri::command]
async fn scan_with_scanner(
    app: tauri::AppHandle,
    scanner: fin_scanner::Scanner,
    options: fin_scanner::ScanOptions,
    stamp: String,
) -> Result<ScanResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        {
            let state = app.state::<Mutex<Core>>();
            lock(&state)?.require_edit()?;
        }
        let scanned = fin_scanner::scan(&scanner, &options).map_err(|e| e.to_string())?;
        let state = app.state::<Mutex<Core>>();
        let mut core = lock(&state)?;
        let filed = core.file_scan(&scanned.pages, &stamp)?;
        core.log_filing("Scanner", &filed, &[]);
        let _ = core.set_scanner_choice(
            &serde_json::json!({ "scanner": scanner, "options": options }).to_string(),
        );
        Ok(ScanResult { filed, pages: scanned.pages.len(), stopped: scanned.stopped })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The scanner and settings used last time, if any.
#[tauri::command]
fn scanner_choice(state: Shared) -> Result<Option<String>, String> {
    Ok(lock(&state)?.scanner_choice())
}

/// File everything waiting in the Inbox folder now.
#[tauri::command]
async fn scan_inbox(app: tauri::AppHandle) -> Result<Option<fin_app::inbox::InboxReport>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let mut core = lock(&state)?;
        core.scan_inbox()
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The Inbox folder a scanner or phone app can save into (created if needed).
#[tauri::command]
fn inbox_folder(state: Shared) -> Result<Option<String>, String> {
    let core = lock(&state)?;
    Ok(core.inbox_folder().map(|p| {
        let _ = std::fs::create_dir_all(&p);
        p.to_string_lossy().to_string()
    }))
}

/// Show the Golden folder ("root") or its Inbox ("inbox") in Finder or Explorer.
#[tauri::command]
fn open_golden_folder(state: Shared, which: String) -> Result<(), String> {
    let core = lock(&state)?;
    let folder = match which.as_str() {
        "inbox" => core.inbox_folder(),
        _ => core.library_root().map(|p| p.to_path_buf()),
    }
    .ok_or("There's no Golden folder yet.")?;
    std::fs::create_dir_all(&folder).map_err(|e| format!("Couldn't open that folder: {e}"))?;
    open_in_browser(&folder.to_string_lossy())
}

/// Open the computer's own scanning app: Image Capture on a Mac, Windows Fax and Scan on
/// Windows (or the Printers & scanners settings when it isn't installed). Returns its name.
#[tauri::command]
fn open_scanner_app() -> Result<String, String> {
    use std::process::Command;
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .args(["-a", "Image Capture"])
            .spawn()
            .map_err(|e| format!("Couldn't open Image Capture: {e}"))?;
        Ok("Image Capture".into())
    }
    #[cfg(target_os = "windows")]
    {
        if Command::new("wfs.exe").spawn().is_ok() {
            return Ok("Windows Fax and Scan".into());
        }
        Command::new("explorer")
            .arg("ms-settings:printers")
            .spawn()
            .map_err(|e| format!("Couldn't open the scanner settings: {e}"))?;
        Ok("Printers & scanners".into())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Command::new("simple-scan")
            .spawn()
            .map_err(|e| format!("Couldn't open a scanning app: {e}"))?;
        Ok("Document Scanner".into())
    }
}

/// Add a transaction by hand; the bank's copy takes it over when it arrives.
#[tauri::command]
fn add_transaction(state: Shared, account_id: i64, day: String, cents: i64, payee: String, category: Option<String>, note: String) -> Result<i64, String> {
    lock(&state)?.add_transaction(account_id, &day, cents, &payee, category.as_deref(), &note)
}

/// Change a hand-entered transaction (the side sheet autosaves it).
#[tauri::command]
fn update_manual_transaction(state: Shared, id: i64, account_id: i64, day: String, cents: i64, payee: String) -> Result<(), String> {
    lock(&state)?.update_manual_transaction(id, account_id, &day, cents, &payee)
}

/// Correct the company Golden read on a bill; remembered for later bills too.
#[tauri::command]
fn rename_biller(state: Shared, document_id: i64, name: String) -> Result<usize, String> {
    lock(&state)?.rename_biller(document_id, &name)
}

/// Bills in the vault with their payments.
#[tauri::command]
fn match_bills(state: Shared) -> Result<fin_app::bills::BillReport, String> {
    lock(&state)?.match_bills()
}

#[tauri::command]
fn link_bill(state: Shared, document_id: i64, txn_id: i64) -> Result<(), String> {
    lock(&state)?.link_bill(document_id, txn_id)
}

#[tauri::command]
fn unlink_bill(state: Shared, document_id: i64) -> Result<(), String> {
    lock(&state)?.unlink_bill(document_id)
}

/// Match receipts in the vault to the charges that paid for them.
#[tauri::command]
fn match_receipts(state: Shared) -> Result<fin_app::receipts::ReceiptReport, String> {
    lock(&state)?.match_receipts()
}

#[tauri::command]
fn link_receipt(state: Shared, document_id: i64, txn_id: i64) -> Result<(), String> {
    lock(&state)?.link_receipt(document_id, txn_id)
}

#[tauri::command]
fn unlink_receipt(state: Shared, document_id: i64) -> Result<(), String> {
    lock(&state)?.unlink_receipt(document_id)
}

#[tauri::command]
fn vault_delete(state: Shared, id: i64) -> Result<(), String> {
    lock(&state)?.vault_delete(id)
}

/// Copy a vault document out to the Exports folder and return where it went.
#[tauri::command]
fn vault_export(app: tauri::AppHandle, state: Shared, id: i64) -> Result<String, String> {
    let (name, bytes) = lock(&state)?.vault_get(id)?;
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("Exports");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Keep only the file name part, so a stored name can't point outside the folder.
    let safe: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') { c } else { '_' })
        .collect();
    let path = dir.join(format!("vault-{id}-{}", safe.trim_start_matches('.')));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

/// Early IRA withdrawals without the 10% penalty (72(t)), by two methods.
#[tauri::command]
fn sepp(balance_cents: i64, age: i32, rate_bp: i64) -> Result<Vec<fin_plan::sepp::Sepp>, String> {
    fin_plan::sepp::calculate_cents(balance_cents, age, rate_bp)
}

/// How much of each year's income falls in each federal bracket (2026 rules), for Plan > Tax rates.
#[tauri::command]
fn tax_by_rate(
    filing: fin_plan::tax::FilingStatus,
    years: Vec<fin_plan::tax::byrate::YearIncome>,
) -> Vec<fin_plan::tax::byrate::YearByRate> {
    fin_plan::tax::byrate::years_by_rate(&fin_plan::tax::FederalTaxYear::y2026(), filing, &years)
}

/// Whether bunching several years of charity into one donor-advised fund gift saves tax.
#[tauri::command]
fn daf_bunching(
    filing: fin_plan::tax::FilingStatus,
    income_cents: i64,
    other_itemized_cents: i64,
    giving_cents: i64,
    years: i32,
) -> Result<fin_plan::daf::Bunching, String> {
    fin_plan::daf::bunching_cents(filing, income_cents, other_itemized_cents, giving_cents, years)
}

/// Interpret a what-if sentence and run the plan with and without it. Nothing is saved.
#[tauri::command]
async fn whatif(
    app: tauri::AppHandle,
    text: String,
    runs: usize,
    on: Option<u32>,
) -> Result<WhatIfReply, String> {
    // Reading the question can take seconds when the built-in model answers, so none of this
    // runs on the async runtime's own threads.
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let prep = lock(&state)?.prepare_whatif_on(&text, today(), on)?;
        prep.run(runs)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Keep a what-if: save its changes into the household.
#[tauri::command]
fn keep_whatif(state: Shared, changes: Vec<Change>) -> Result<Household, String> {
    lock(&state)?.apply_changes(&changes)
}

#[tauri::command]
fn list_scenarios(state: Shared) -> Result<Vec<fin_app::scenarios::SavedScenario>, String> {
    lock(&state)?.list_scenarios()
}

#[tauri::command]
fn save_scenario(state: Shared, name: String, changes: Vec<Change>) -> Result<fin_app::scenarios::SavedScenario, String> {
    lock(&state)?.save_scenario(&name, &changes, today())
}

#[tauri::command]
fn rename_scenario(state: Shared, id: u32, name: String) -> Result<fin_app::scenarios::SavedScenario, String> {
    lock(&state)?.rename_scenario(id, &name)
}

#[tauri::command]
fn duplicate_scenario(state: Shared, id: u32) -> Result<fin_app::scenarios::SavedScenario, String> {
    lock(&state)?.duplicate_scenario(id)
}

#[tauri::command]
fn move_scenario(state: Shared, id: u32, by: i32) -> Result<Vec<fin_app::scenarios::SavedScenario>, String> {
    lock(&state)?.move_scenario(id, by)
}

#[tauri::command]
fn delete_scenario(state: Shared, id: u32) -> Result<(), String> {
    lock(&state)?.delete_scenario(id)
}

/// Run the current plan and up to three saved scenarios side by side.
#[tauri::command]
async fn compare_scenarios(app: tauri::AppHandle, ids: Vec<u32>, runs: usize) -> Result<fin_app::scenarios::CompareReply, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let prep = lock(&state)?.prepare_compare(&ids, today())?;
        prep.run(runs)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn make_plan(state: Shared, id: u32) -> Result<Household, String> {
    lock(&state)?.make_plan(id)
}

#[tauri::command]
fn undoable_plan(state: Shared) -> Result<Option<String>, String> {
    lock(&state)?.undoable_plan()
}

#[tauri::command]
fn undo_make_plan(state: Shared) -> Result<Household, String> {
    lock(&state)?.undo_make_plan()
}

/// The Base plan and every alternate plan, each with its success rate, for the plans panel.
#[tauri::command]
async fn plan_cards(app: tauri::AppHandle, runs: usize) -> Result<Vec<fin_app::plans::PlanCard>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let prep = lock(&state)?.prepare_plan_cards(today())?;
        Ok(prep.run(runs))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Start an alternate plan, the same as the Base plan until changed, and view it.
#[tauri::command]
fn new_plan(state: Shared, name: String) -> Result<fin_app::scenarios::SavedScenario, String> {
    let app = lock(&state)?;
    let p = app.new_plan(&name)?;
    app.set_active_plan(Some(p.id))?;
    Ok(p)
}

/// Which alternate plans have one Base item.
#[tauri::command]
fn item_plans(state: Shared, key: String, list: String, id: String) -> Result<Vec<fin_app::plans::ItemInPlan>, String> {
    lock(&state)?.item_plans(&key, &list, &id)
}

/// Put one Base item in exactly these alternate plans.
#[tauri::command]
fn set_item_plans(state: Shared, key: String, list: String, id: String, include: Vec<u32>) -> Result<Vec<fin_app::plans::ItemInPlan>, String> {
    lock(&state)?.set_item_plans(&key, &list, &id, &include)
}

/// Which items the viewed alternate changed or has on its own.
#[tauri::command]
fn item_states(state: Shared, plan: u32, key: String, list: String) -> Result<std::collections::BTreeMap<String, String>, String> {
    lock(&state)?.item_states(plan, &key, &list)
}

/// Make an alternate's version of one item the Base plan's.
#[tauri::command]
fn use_in_base(state: Shared, plan: u32, key: String, list: String, id: String) -> Result<(), String> {
    lock(&state)?.use_in_base(plan, &key, &list, &id)
}

/// The plan being viewed, with its name.
#[tauri::command]
fn viewed_plan(state: Shared) -> Result<fin_app::plans::ViewedPlan, String> {
    lock(&state)?.viewed_plan()
}

/// View a plan: an alternate's id, or none for the Base plan.
#[tauri::command]
fn set_active_plan(state: Shared, plan: Option<u32>) -> Result<(), String> {
    lock(&state)?.set_active_plan(plan)
}

/// Answer a plain-words question about spending, income, savings, net worth or balances.
/// Off the main thread: the question may go to a model, local or Turtle AI cloud, which can
/// take seconds, and the window must keep responding meanwhile.
#[tauri::command]
async fn ask(app: tauri::AppHandle, question: String) -> Result<fin_app::ask::Answer, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let core = lock(&state)?;
        core.ask(&question)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ask for suggested changes ("tidy up my categories"): a batch to approve, or None.
/// Off the main thread: categories may come from the local model.
#[tauri::command]
async fn ask_changes(
    app: tauri::AppHandle,
    question: String,
) -> Result<Option<fin_app::ask_changes::ChangeBatch>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let mut core = lock(&state)?;
        if !fin_app::ask_changes::asks_for_changes(&question) {
            return Ok(None);
        }
        core.ask_for_changes(&question)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn decide_ask_batch(
    state: Shared,
    batch: String,
    approve: Vec<String>,
) -> Result<fin_app::ask_changes::BatchOutcome, String> {
    lock(&state)?.decide_batch(&batch, &approve)
}

#[tauri::command]
fn accounts(state: Shared) -> Result<Vec<AccountRow>, String> {
    lock(&state)?.accounts()
}

#[tauri::command]
fn cash_flow(
    state: Shared,
    from: String,
    to: String,
    grain: String,
    side: Option<String>,
) -> Result<Vec<PeriodRow>, String> {
    lock(&state)?.side_cash_flow_str(&from, &to, &grain, side.as_deref())
}

#[tauri::command]
fn business_enabled(state: Shared) -> Result<bool, String> {
    Ok(lock(&state)?.business_enabled())
}

#[tauri::command]
fn set_business_enabled(state: Shared, on: bool) -> Result<(), String> {
    lock(&state)?.set_business_enabled(on)
}

#[tauri::command]
fn yearly_returns(state: Shared) -> Result<fin_app::returns::ReturnsReport, String> {
    lock(&state)?.yearly_returns()
}

#[tauri::command]
fn set_portfolio_year(
    state: Shared,
    year: fin_app::returns::PortfolioYear,
) -> Result<fin_app::returns::ReturnsReport, String> {
    lock(&state)?.set_portfolio_year(year)
}

#[tauri::command]
fn remove_portfolio_year(state: Shared, year: i32) -> Result<fin_app::returns::ReturnsReport, String> {
    lock(&state)?.remove_portfolio_year(year)
}

#[tauri::command]
fn suggested_added(state: Shared, year: i32) -> Result<i64, String> {
    lock(&state)?.suggested_added(year)
}

#[tauri::command]
fn options_summary(state: Shared) -> Result<fin_app::stock_options::OptionsSummary, String> {
    lock(&state)?.options_summary()
}

#[tauri::command]
fn option_grants(state: Shared) -> Result<Vec<fin_app::stock_options::StoredGrant>, String> {
    lock(&state)?.option_grants()
}

#[tauri::command]
fn save_option_grant(
    state: Shared,
    index: Option<usize>,
    grant: fin_app::stock_options::StoredGrant,
) -> Result<fin_app::stock_options::OptionsSummary, String> {
    lock(&state)?.save_option_grant(index, grant)
}

#[tauri::command]
fn delete_option_grant(state: Shared, index: usize) -> Result<fin_app::stock_options::OptionsSummary, String> {
    lock(&state)?.delete_option_grant(index)
}

#[tauri::command]
fn add_options_to_plan(state: Shared) -> Result<usize, String> {
    lock(&state)?.add_options_to_plan()
}

#[tauri::command]
fn set_account_group(state: Shared, account_id: i64, group: Option<String>) -> Result<(), String> {
    lock(&state)?.set_account_group(account_id, group.as_deref())
}

#[tauri::command]
fn set_account_side(state: Shared, account_id: i64, side: String) -> Result<(), String> {
    lock(&state)?.set_account_side(account_id, &side)
}

#[tauri::command]
fn set_txn_side(state: Shared, id: i64, side: String, remember: Option<bool>) -> Result<usize, String> {
    lock(&state)?.move_txn_side(id, &side, remember.unwrap_or(false))
}

#[tauri::command]
fn owner_choices(state: Shared) -> Result<Vec<fin_app::owners::OwnerChoice>, String> {
    lock(&state)?.owner_choices()
}

#[tauri::command]
fn set_account_owner(state: Shared, account_id: i64, owner: String) -> Result<(), String> {
    lock(&state)?.set_account_owner(account_id, &owner)
}

#[tauri::command]
fn set_txn_owner(state: Shared, id: i64, owner: Option<String>) -> Result<(), String> {
    lock(&state)?.set_txn_owner(id, owner.as_deref())
}

#[tauri::command]
fn set_split_owners(state: Shared, id: i64, owners: Vec<Option<String>>) -> Result<(), String> {
    lock(&state)?.set_split_owners(id, &owners)
}

#[tauri::command]
fn side_suggestions(state: Shared) -> Result<Vec<fin_app::business::SideSuggestion>, String> {
    lock(&state)?.side_suggestions()
}

#[tauri::command]
fn schedule_c(state: Shared, year: i32) -> Result<fin_app::schedule_c::ScheduleC, String> {
    lock(&state)?.schedule_c(year)
}

#[tauri::command]
fn schedule_c_lines() -> Vec<fin_app::schedule_c::LineChoice> {
    fin_app::schedule_c::line_choices()
}

#[tauri::command]
fn set_schedule_c_line(state: Shared, category: String, line: Option<String>) -> Result<(), String> {
    lock(&state)?.set_schedule_c_line(&category, line.as_deref())
}

#[tauri::command]
fn quarterly_estimate(state: Shared) -> Result<fin_app::schedule_c::QuarterlyEstimate, String> {
    lock(&state)?.quarterly_estimate()
}

#[tauri::command]
fn estimated_payments(state: Shared, year: i32) -> Result<Vec<fin_app::est_payments::EstPayment>, String> {
    Ok(lock(&state)?.estimated_payments(year))
}

#[tauri::command]
fn add_estimated_payment(
    state: Shared,
    year: i32,
    day: String,
    cents: i64,
    kind: String,
    txn_id: Option<i64>,
) -> Result<fin_app::est_payments::EstPayment, String> {
    lock(&state)?.add_estimated_payment(year, &day, cents, &kind, txn_id)
}

#[tauri::command]
fn remove_estimated_payment(state: Shared, id: i64) -> Result<(), String> {
    lock(&state)?.remove_estimated_payment(id)
}

#[tauri::command]
fn found_estimated_payments(state: Shared, year: i32) -> Result<Vec<fin_app::est_payments::FoundPayment>, String> {
    lock(&state)?.found_estimated_payments(year)
}

#[tauri::command]
fn prior_year_tax(state: Shared) -> Result<Option<fin_app::schedule_c::PriorYearTax>, String> {
    Ok(lock(&state)?.prior_year_tax())
}

#[tauri::command]
fn set_prior_year_tax(state: Shared, prior: Option<fin_app::schedule_c::PriorYearTax>) -> Result<(), String> {
    lock(&state)?.set_prior_year_tax(prior)
}

#[tauri::command]
fn plan_from_books(state: Shared) -> Result<fin_app::plan_link::PlanFromBooks, String> {
    lock(&state)?.plan_from_books()
}

#[tauri::command]
fn use_books_spending(state: Shared) -> Result<i64, String> {
    lock(&state)?.use_books_spending()
}

#[tauri::command]
fn use_books_business(state: Shared) -> Result<i64, String> {
    lock(&state)?.use_books_business()
}

#[tauri::command]
fn budget_status(state: Shared, day: String, grain: String, side: Option<String>) -> Result<Vec<BudgetRow>, String> {
    lock(&state)?.side_budget_status(&day, &grain, side.as_deref())
}

#[tauri::command]
fn set_budget_rollover(state: Shared, category: String, on: bool, side: Option<String>) -> Result<(), String> {
    lock(&state)?.set_side_rollover(&category, on, side.as_deref()).map(|_| ())
}

#[tauri::command]
fn cancel_marks(state: Shared) -> Result<Vec<String>, String> {
    lock(&state)?.cancel_marks()
}

#[tauri::command]
fn set_cancel_mark(state: Shared, payee: String, on: bool) -> Result<Vec<String>, String> {
    lock(&state)?.set_cancel_mark(&payee, on)
}

#[tauri::command]
fn add_holding(state: Shared, name: String, kind: String, value_cents: i64) -> Result<(), String> {
    lock(&state)?.add_holding(&name, &kind, value_cents)
}

#[tauri::command]
fn add_manual_account(state: Shared, name: String, kind: String, balance_cents: i64) -> Result<i64, String> {
    lock(&state)?.add_manual_account(&name, &kind, balance_cents)
}

#[tauri::command]
fn add_debt(state: Shared, debt: fin_app::add_accounts::NewDebt) -> Result<i64, String> {
    lock(&state)?.add_debt(&debt)
}

#[tauri::command]
fn add_mortgage(state: Shared, mortgage: fin_app::mortgage::NewMortgage) -> Result<i64, String> {
    lock(&state)?.add_mortgage(&mortgage)
}

#[tauri::command]
fn mortgage_details(state: Shared, account_id: i64) -> Result<fin_app::mortgage::MortgageDetails, String> {
    lock(&state)?.mortgage_details(account_id)
}

#[tauri::command]
fn mortgage_summary(state: Shared, account_id: i64) -> Result<fin_app::mortgage::MortgageSummary, String> {
    lock(&state)?.mortgage_summary(account_id)
}

#[tauri::command]
fn preview_mortgage(
    state: Shared,
    details: fin_app::mortgage::MortgageDetails,
    owed_cents: Option<i64>,
    home_value_cents: Option<i64>,
) -> Result<fin_app::mortgage::MortgageSummary, String> {
    lock(&state)?.preview_mortgage(&details, owed_cents, home_value_cents)
}

#[tauri::command]
fn set_mortgage(
    state: Shared,
    account_id: i64,
    details: fin_app::mortgage::MortgageDetails,
    owed_cents: Option<i64>,
) -> Result<fin_app::mortgage::MortgageSummary, String> {
    lock(&state)?.set_mortgage(account_id, &details, owed_cents)
}

/// Read a mortgage statement for the form. Off the async runtime, since a scan is read by OCR.
#[tauri::command]
async fn read_mortgage_statement(app: tauri::AppHandle, bytes: Vec<u8>) -> Result<fin_app::mortgage::StatementFill, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let core = lock(&state)?;
        core.read_mortgage_statement(&bytes)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn mortgage_homes(state: Shared) -> Result<Vec<(i64, String, i64)>, String> {
    lock(&state)?.homes()
}

#[tauri::command]
fn mortgage_tax_year(state: Shared) -> Result<fin_app::mortgage::MortgageTax, String> {
    lock(&state)?.mortgage_tax_year()
}

/// Rough AI value of something the person owns. Off the async runtime, since a model can take
/// seconds; nothing is saved.
#[tauri::command]
async fn estimate_value(app: tauri::AppHandle, kind: String, description: String) -> Result<fin_app::estimate::ValueEstimate, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let core = lock(&state)?;
        core.estimate_value(&kind, &description)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn watch_lists(state: Shared) -> Result<Vec<fin_app::watchlists::WatchList>, String> {
    lock(&state)?.watch_lists()
}

#[tauri::command]
fn save_watch_lists(state: Shared, lists: Vec<fin_app::watchlists::WatchList>) -> Result<Vec<fin_app::watchlists::WatchList>, String> {
    lock(&state)?.save_watch_lists(lists)
}

#[tauri::command]
fn set_budget(state: Shared, category: String, monthly_cents: i64, side: Option<String>) -> Result<(), String> {
    lock(&state)?.set_side_budget(&category, monthly_cents, side.as_deref()).map(|_| ())
}

#[tauri::command]
fn budget_fill(state: Shared, day: String, months: u32, side: Option<String>) -> Result<fin_app::budget_fill::BudgetFill, String> {
    lock(&state)?.budget_fill(&day, months, side.as_deref())
}

#[tauri::command]
fn budget_groups(state: Shared, day: String, side: Option<String>) -> Result<Vec<fin_app::budget_groups::BudgetGroup>, String> {
    lock(&state)?.budget_groups(&day, side.as_deref())
}

#[tauri::command]
fn budget_grid(state: Shared, from: String, grain: String, count: usize, side: Option<String>) -> Result<fin_app::budget_plan::BudgetGrid, String> {
    lock(&state)?.budget_grid(&from, &grain, count, side.as_deref())
}

#[tauri::command]
fn set_budget_months(state: Shared, category: String, months: Vec<String>, cents: Option<i64>, side: Option<String>) -> Result<(), String> {
    lock(&state)?.set_budget_months(&category, &months, cents, side.as_deref())
}

#[tauri::command]
fn set_planned_income(state: Shared, category: String, monthly_cents: i64, side: Option<String>) -> Result<(), String> {
    lock(&state)?.set_planned_income(&category, monthly_cents, side.as_deref())
}

#[tauri::command]
fn set_budget_kind(state: Shared, category: String, kind: String) -> Result<(), String> {
    lock(&state)?.set_budget_kind(&category, &kind)
}

#[tauri::command]
fn category_list(state: Shared) -> Result<Vec<fin_app::categories::CategoryRow>, String> {
    lock(&state)?.category_list()
}

#[tauri::command]
fn add_category(state: Shared, name: String, kind: String, group: Option<String>) -> Result<(), String> {
    lock(&state)?.add_category(&name, &kind, group.as_deref())
}

#[tauri::command]
fn rename_category(state: Shared, old: String, new: String) -> Result<(), String> {
    lock(&state)?.rename_category(&old, &new)
}

#[tauri::command]
fn merge_category(
    state: Shared,
    from: String,
    into: String,
    rewrite_rules: bool,
) -> Result<fin_app::categories::MergeResult, String> {
    lock(&state)?.merge_category(&from, &into, rewrite_rules)
}

#[tauri::command]
fn set_category_hidden(state: Shared, name: String, hidden: bool) -> Result<(), String> {
    lock(&state)?.set_category_hidden(&name, hidden)
}

#[tauri::command]
fn set_category_group(state: Shared, name: String, group: Option<String>) -> Result<(), String> {
    lock(&state)?.set_category_group(&name, group.as_deref())
}

#[tauri::command]
fn set_category_parent(state: Shared, name: String, parent: Option<String>) -> Result<(), String> {
    lock(&state)?.set_category_parent(&name, parent.as_deref())
}

#[tauri::command]
fn move_category(state: Shared, name: String, parent: Option<String>, order: Vec<String>) -> Result<(), String> {
    lock(&state)?.move_category(&name, parent.as_deref(), &order)
}

#[tauri::command]
fn category_parents(state: Shared) -> Result<std::collections::BTreeMap<String, String>, String> {
    Ok(lock(&state)?.category_parents())
}

#[tauri::command]
fn category_overview(state: Shared, day: String, grain: String, side: Option<String>) -> Result<fin_app::category_tree::CategoryOverview, String> {
    lock(&state)?.category_overview(&day, &grain, side.as_deref())
}

#[tauri::command]
fn weekly_recap(state: Shared) -> Result<fin_app::recap::WeeklyRecap, String> {
    lock(&state)?.weekly_recap()
}

#[tauri::command]
fn mark_recap_seen(state: Shared, week_of: String) -> Result<(), String> {
    lock(&state)?.mark_recap_seen(&week_of)
}

#[tauri::command]
fn needs_wants(state: Shared, day: String) -> Result<fin_app::needs_wants::NeedsWants, String> {
    lock(&state)?.needs_wants(&day)
}

#[tauri::command]
fn set_category_need(state: Shared, category: String, need: Option<bool>) -> Result<(), String> {
    lock(&state)?.set_category_need(&category, need)
}

#[tauri::command]
fn aca_estimate(ages: Vec<i32>, household_size: i64, income_cents: i64) -> Result<fin_plan::aca::AcaEstimate, String> {
    fin_plan::aca::estimate(&ages, household_size, income_cents, fin_plan::aca::BENCHMARK_40_MONTHLY_CENTS)
}

#[tauri::command]
fn apply_budget_fill(
    state: Shared,
    picks: Vec<fin_app::budget_fill::BudgetPick>,
    total: bool,
    side: Option<String>,
) -> Result<(), String> {
    lock(&state)?.apply_budget_fill(&picks, total, side.as_deref()).map(|_| ())
}

#[tauri::command]
fn refine_plan(state: Shared) -> Result<fin_app::refine::Refine, String> {
    lock(&state)?.refine_plan()
}

#[tauri::command]
fn keep_assumption(state: Shared, key: String) -> Result<fin_app::refine::Refine, String> {
    lock(&state)?.keep_assumption(&key)
}

#[tauri::command]
fn keep_all_assumptions(state: Shared) -> Result<fin_app::refine::Refine, String> {
    lock(&state)?.keep_all_assumptions()
}

#[tauri::command]
fn plan_check(state: Shared) -> Result<fin_app::plan_check::PlanCheck, String> {
    lock(&state)?.plan_check()
}

#[tauri::command]
fn balance_sheet(state: Shared) -> Result<fin_app::balance::BalanceSheet, String> {
    lock(&state)?.balance_sheet()
}

#[tauri::command]
fn read_paystub(state: Shared, text: String) -> Result<fin_app::paystub::PaystubSummary, String> {
    lock(&state)?.read_paystub(&text)
}

/// Read a Social Security Statement's text. Changes nothing.
#[tauri::command]
fn read_ssa_statement(
    state: Shared,
    text: String,
) -> Result<fin_app::ssa::SsaSummary, String> {
    lock(&state)?.read_ssa_statement(&text)
}

/// Set a person's yearly Social Security from a statement; `claim` is "62", "fra" or "70".
#[tauri::command]
fn apply_ssa_statement(
    state: Shared,
    text: String,
    person: usize,
    claim: String,
) -> Result<i64, String> {
    lock(&state)?.apply_ssa_statement(&text, person, &claim)
}

#[tauri::command]
fn apply_paystub(
    state: Shared,
    text: String,
    person: usize,
) -> Result<fin_app::household::StreamRow, String> {
    lock(&state)?.apply_paystub(&text, person)
}

#[tauri::command]
fn suggest_allocation(
    state: Shared,
    yearly_savings_cents: i64,
) -> Result<fin_app::allocate::Allocation, String> {
    lock(&state)?.suggest_allocation(yearly_savings_cents)
}

#[tauri::command]
fn set_opening_balance(state: Shared, account_id: i64, cents: i64) -> Result<(), String> {
    lock(&state)?.set_opening_balance(account_id, cents)
}

#[tauri::command]
fn set_amounts_reversed(
    state: Shared,
    account_id: i64,
    reversed: Option<bool>,
) -> Result<(), String> {
    lock(&state)?.set_amounts_reversed(account_id, reversed)
}

#[tauri::command]
fn recurring(
    state: Shared,
    from: String,
    to: String,
) -> Result<Vec<fin_app::recurring::Recurring>, String> {
    lock(&state)?.recurring(&from, &to)
}

/// The lines behind one recurring item, with their account and statement.
#[tauri::command]
fn recurring_lines(
    state: Shared,
    payee: String,
    money_in: bool,
    from: String,
    to: String,
) -> Result<Vec<fin_app::recurring::LineSource>, String> {
    lock(&state)?.recurring_lines(&payee, money_in, &from, &to)
}

/// These lines with their account and statement.
#[tauri::command]
fn line_sources(state: Shared, ids: Vec<i64>) -> Result<Vec<fin_app::recurring::LineSource>, String> {
    lock(&state)?.line_sources(&ids)
}

/// Give these lines one category and learn their merchants. Returns how many changed.
#[tauri::command]
fn set_lines_category(state: Shared, ids: Vec<i64>, category: String) -> Result<usize, String> {
    lock(&state)?.set_lines_category(&ids, &category)
}

/// Say a regular deposit is not pay, or is after all.
#[tauri::command]
fn set_not_pay(state: Shared, payee: String, not_pay: bool) -> Result<(), String> {
    lock(&state)?.set_not_pay(&payee, not_pay)
}

/// Open a document kept in Documents in the computer's viewer (from a copy in Exports).
#[tauri::command]
fn vault_open(app: tauri::AppHandle, state: Shared, id: i64) -> Result<(), String> {
    let path = vault_export(app, state, id)?;
    open_in_browser(&path)
}

/// Raise an operating-system notification. The text is generic on purpose: banners can show
/// on a locked screen, so no amounts or names go into them.
#[tauri::command]
fn os_notify(app: tauri::AppHandle, count: u32) -> Result<(), String> {
    use tauri_plugin_notification::NotificationExt;
    let body = if count == 1 {
        "Your plan has a new heads-up. Open Golden to see it."
    } else {
        "Your plan has new heads-ups. Open Golden to see them."
    };
    app.notification()
        .builder()
        .title("Golden")
        .body(body)
        .show()
        .map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct CareCost {
    annual_cents: i64,
    national: bool,
}

/// Typical yearly cost of a kind of long-term care in a state (CareScout survey, 2025).
#[tauri::command]
fn care_cost(state: String, kind: String) -> Result<CareCost, String> {
    let care = fin_plan::carecost::Care::from_key(&kind).ok_or("Unknown kind of care.")?;
    let c = fin_plan::carecost::cost(&state, care);
    Ok(CareCost {
        annual_cents: c.annual.cents(),
        national: c.national_fallback,
    })
}

#[tauri::command]
fn mortgage_offset(
    balance_cents: i64,
    rate_bp: i64,
    years_left: i32,
    offset_cents: i64,
) -> Result<fin_app::offset::OffsetEffect, String> {
    fin_app::offset::mortgage_offset(balance_cents, rate_bp, years_left, offset_cents)
}

#[tauri::command]
fn debt_plan(state: Shared, extra_cents: i64) -> Result<fin_app::debts::DebtPlan, String> {
    lock(&state)?.debt_plan(extra_cents)
}

#[tauri::command]
fn set_debt_terms(
    state: Shared,
    name: String,
    apr_bp: i64,
    min_cents: i64,
) -> Result<(), String> {
    lock(&state)?.set_debt_terms(&name, apr_bp, min_cents)
}

#[tauri::command]
fn month_close_check(state: Shared, month: String) -> Result<fin_app::close::CloseReport, String> {
    lock(&state)?.month_close_check(&month)
}

#[tauri::command]
fn close_month(state: Shared, month: String) -> Result<fin_app::close::CloseReport, String> {
    lock(&state)?.close_month(&month)
}

#[tauri::command]
fn reopen_month(state: Shared, month: String) -> Result<fin_app::close::CloseReport, String> {
    lock(&state)?.reopen_month(&month)
}

#[tauri::command]
fn insights(state: Shared) -> Result<Vec<fin_app::insights::Insight>, String> {
    lock(&state)?.insights()
}

#[tauri::command]
fn model_settings(state: Shared) -> Result<fin_app::localmodel::ModelSettings, String> {
    lock(&state)?.model_settings()
}

#[tauri::command]
fn set_model(state: Shared, endpoint: String, name: String) -> Result<fin_app::localmodel::ModelSettings, String> {
    lock(&state)?.set_model(&endpoint, &name)
}

/// The model folder every Turtlebox app shares (docs/SHARED_MODELS.md), so a model is downloaded once.
fn models_dir(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(fin_ai::shared::shared_models_dir(&app.path().data_dir().map_err(|e| e.to_string())?))
}

const APP_ID: &str = "golden";

/// Move models from Golden's old private folder into the shared one, once per start.
fn migrate_models(app: &tauri::AppHandle) {
    let (Ok(shared), Ok(old)) = (models_dir(app), app.path().app_data_dir().map(|d| d.join("models"))) else { return };
    match fin_ai::shared::migrate_from(&old, &shared) {
        Ok(moved) if !moved.is_empty() => {
            let done: Vec<String> = moved.into_iter().filter(|n| !n.ends_with(".partial")).collect();
            let _ = fin_ai::shared::register_use(&shared, APP_ID, &done);
        }
        Ok(_) => {}
        Err(e) => eprintln!("could not move models to the shared folder: {e}"),
    }
}

/// Adapts the built-in model to the what-if chat. Holds the model's catalog id for the usage log.
struct EngineCompleter(fin_ai::Engine, String);

impl fin_app::model::Completer for EngineCompleter {
    fn complete(&self, prompt: &str) -> Result<String, String> {
        self.complete_task("whatif", prompt)
    }

    fn complete_task(&self, task: &str, prompt: &str) -> Result<String, String> {
        self.complete_task_metered(task, prompt).0
    }

    fn complete_task_metered(&self, task: &str, prompt: &str) -> (Result<String, String>, fin_app::model::Meter) {
        let mut meter = fin_app::model::Meter {
            provider: fin_app::activity::PROVIDER_BUILT_IN.into(),
            model: self.1.clone(),
            tokens: None,
        };
        let Some(spec) = fin_ai::task::by_id(task) else {
            return (Err(format!("unknown model task {task}")), meter);
        };
        let (out, tokens) = self.0.run_task_metered(spec, &[("input", prompt)]);
        meter.tokens = tokens.map(|t| (t.input, t.output));
        (out.map(|o| o.raw).map_err(|e| e.to_string()), meter)
    }
}

/// Start using the downloaded model for the what-if chat, or stop when it is not on disk.
fn attach_model(app: &tauri::AppHandle) {
    let completer = models_dir(app).ok().and_then(|dir| {
        let catalog = fin_ai::Catalog::builtin();
        let id = fin_ai::manager::status(&catalog, fin_ai::hardware::total_ram_gb(), &dir).ok()?.id;
        let path = fin_ai::manager::installed_path(&catalog, &id, &dir)?;
        if let Some(file) = path.file_name().map(|n| n.to_string_lossy().to_string()) {
            let _ = fin_ai::shared::register_use(&dir, APP_ID, &[file]);
        }
        let engine = fin_ai::Engine::new(fin_ai::llama::LlamaCppBackend::new(path), fin_ai::engine::IDLE_UNLOAD);
        Some(std::sync::Arc::new(EngineCompleter(engine, id)) as std::sync::Arc<dyn fin_app::model::Completer + Sync>)
    });
    let state = app.state::<Mutex<Core>>();
    state.lock().unwrap_or_else(|e| e.into_inner()).set_embedded_model(completer);
}

#[tauri::command]
fn model_status(app: tauri::AppHandle) -> Result<fin_ai::manager::ModelStatus, String> {
    fin_ai::manager::status(&fin_ai::Catalog::builtin(), fin_ai::hardware::total_ram_gb(), &models_dir(&app)?)
}

#[tauri::command]
fn start_model_download(
    app: tauri::AppHandle,
    state: State<'_, std::sync::Arc<fin_ai::manager::DownloadState>>,
    id: String,
) -> Result<(), String> {
    let entry = fin_ai::Catalog::builtin().get(&id).cloned().ok_or("Unknown model.")?;
    state.begin(&entry)?;
    let dir = models_dir(&app)?;
    let handle = app.clone();
    let st = state.inner().clone();
    tauri::async_runtime::spawn(async move {
        st.run(&entry, &dir).await;
        attach_model(&handle);
    });
    Ok(())
}

#[tauri::command]
fn model_progress(state: State<'_, std::sync::Arc<fin_ai::manager::DownloadState>>) -> fin_ai::manager::DownloadProgress {
    state.progress()
}

/// Stop the model download. A pause keeps the partial file so the next start resumes; a cancel
/// (`discard`) deletes it.
#[tauri::command]
fn cancel_model_download(state: State<'_, std::sync::Arc<fin_ai::manager::DownloadState>>, discard: Option<bool>) {
    if discard.unwrap_or(false) {
        state.cancel();
    } else {
        state.pause();
    }
}

#[tauri::command]
fn remove_model(app: tauri::AppHandle, id: String) -> Result<(), String> {
    fin_ai::manager::remove(&fin_ai::Catalog::builtin(), &id, &models_dir(&app)?, APP_ID)?;
    attach_model(&app);
    Ok(())
}

/// Ask the model to suggest categories for lines that have none. Off the async runtime, since a
/// model can take seconds.
#[tauri::command]
async fn suggest_categories(app: tauri::AppHandle) -> Result<Vec<fin_app::ai::CategorySuggestion>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let core = lock(&state)?;
        core.suggest_categories()
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Explain a plan result in plain English, from a few rounded facts only.
#[tauri::command]
async fn explain_result(
    app: tauri::AppHandle,
    facts: fin_app::explain::ExplainFacts,
) -> Result<fin_app::explain::Explanation, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let core = lock(&state)?;
        Ok(core.explain_result(&facts))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Suggest which assumption options suit this household. Nothing is saved.
#[tauri::command]
async fn suggest_assumptions(app: tauri::AppHandle) -> Result<Vec<fin_app::suggest::AssumptionSuggestion>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let core = lock(&state)?;
        core.suggest_assumptions()
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Every model run this session (timings and sizes only, never the text).
#[tauri::command]
fn ai_activity(state: Shared) -> Result<Vec<fin_app::activity::ActivityEntry>, String> {
    Ok(lock(&state)?.ai_activity())
}

#[tauri::command]
fn clear_ai_activity(state: Shared) -> Result<(), String> {
    lock(&state)?.clear_ai_activity();
    Ok(())
}

/// Settings, Usage: AI calls over the last `days` days, from the encrypted usage log.
#[tauri::command]
fn ai_usage(state: Shared, days: u32) -> Result<fin_app::ai_usage::AiUsage, String> {
    lock(&state)?.ai_usage(days)
}

/// Forget the AI usage history.
#[tauri::command]
fn clear_ai_usage(state: Shared) -> Result<(), String> {
    lock(&state)?.clear_ai_usage()
}

/// Delete everything in one step. The caller must send the word DELETE.
#[tauri::command]
fn erase_all_data(state: Shared, confirm: String) -> Result<(), String> {
    lock(&state)?.erase_all_data(&confirm)
}

#[tauri::command]
fn connections(state: Shared) -> Result<fin_app::connections::Connections, String> {
    lock(&state)?.connections()
}

#[tauri::command]
fn setup_progress(state: Shared) -> Result<fin_app::setup::Setup, String> {
    lock(&state)?.setup_progress()
}

/// Staged setup: where it stands, stage by stage.
#[tauri::command]
fn onboarding(state: Shared) -> Result<fin_app::onboarding::Onboarding, String> {
    lock(&state)?.onboarding()
}

/// Answer a setup section ("none", "later" or "done"); no answer takes it back.
#[tauri::command]
fn set_onboarding_answer(
    state: Shared,
    key: String,
    answer: Option<String>,
) -> Result<fin_app::onboarding::Onboarding, String> {
    lock(&state)?.set_onboarding_answer(&key, answer.as_deref())
}

/// Finish the setup stage being worked on.
#[tauri::command]
fn finish_onboarding_stage(state: Shared, stage: u8) -> Result<fin_app::onboarding::Onboarding, String> {
    lock(&state)?.finish_onboarding_stage(stage)
}

/// Say whose pay a paycheck is in setup; no name forgets it.
#[tauri::command]
fn set_onboarding_pay_name(
    state: Shared,
    payee: String,
    name: Option<String>,
) -> Result<fin_app::onboarding::Onboarding, String> {
    lock(&state)?.set_onboarding_pay_name(&payee, name.as_deref())
}

/// Skip the setup stages and open every screen now.
#[tauri::command]
fn skip_onboarding(state: Shared) -> Result<fin_app::onboarding::Onboarding, String> {
    lock(&state)?.skip_onboarding()
}

/// "I'm done with setup": take Set up Golden out of the sidebar (false brings it back).
#[tauri::command]
fn back_onboarding_stage(state: Shared, stage: u8) -> Result<fin_app::onboarding::Onboarding, String> {
    lock(&state)?.back_onboarding_stage(stage)
}

#[tauri::command]
fn save_pay_source(state: Shared, source: fin_app::onboarding::PaySource) -> Result<fin_app::onboarding::Onboarding, String> {
    lock(&state)?.save_pay_source(source)
}

#[tauri::command]
fn remove_pay_source(state: Shared, id: String) -> Result<fin_app::onboarding::Onboarding, String> {
    lock(&state)?.remove_pay_source(&id)
}

/// A paystub added in setup's pay step: filed in Documents, read, and added as pay.
#[tauri::command]
async fn add_paystub(app: tauri::AppHandle, name: String, bytes: Vec<u8>) -> Result<fin_app::onboarding::Onboarding, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Core>>();
        let mut core = lock(&state)?;
        core.add_paystub(&name, &bytes)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn hide_onboarding(state: Shared, hidden: bool) -> Result<fin_app::onboarding::Onboarding, String> {
    lock(&state)?.hide_onboarding(hidden)
}

#[tauri::command]
fn goals(state: Shared) -> Result<Vec<fin_app::goals::GoalRow>, String> {
    lock(&state)?.goals()
}

#[tauri::command]
fn set_goal(state: Shared, goal: fin_app::goals::Goal) -> Result<(), String> {
    lock(&state)?.set_goal(goal)
}

#[tauri::command]
fn remove_goal(state: Shared, name: String) -> Result<(), String> {
    lock(&state)?.remove_goal(&name)
}

#[tauri::command]
fn pay_down(
    state: Shared,
    mode: Option<String>,
    extra_cents: Option<i64>,
) -> Result<fin_app::paydown::PayDown, String> {
    lock(&state)?.pay_down(mode, extra_cents)
}

#[tauri::command]
fn set_pay_down_settings(
    state: Shared,
    settings: fin_app::paydown::PayDownSettings,
) -> Result<(), String> {
    lock(&state)?.set_pay_down_settings(settings)
}

/// Start (or restart) tracking real net worth against the plan's projection.
#[tauri::command]
fn start_progress(state: Shared) -> Result<(), String> {
    lock(&state)?.start_progress_tracking()
}

#[tauri::command]
fn stop_progress(state: Shared) -> Result<(), String> {
    lock(&state)?.stop_progress_tracking()
}

#[tauri::command]
fn add_journal_entry(state: Shared, date: String, savings_cents: i64, note: String) -> Result<(), String> {
    lock(&state)?.add_journal_entry(&date, savings_cents, &note)
}

#[tauri::command]
fn remove_journal_entry(state: Shared, date: String) -> Result<(), String> {
    lock(&state)?.remove_journal_entry(&date)
}

#[tauri::command]
fn progress(state: Shared) -> Result<Option<fin_app::progress::ProgressReport>, String> {
    lock(&state)?.progress()
}

/// Month-end net worth the person recorded for the years before their statements.
#[tauri::command]
fn past_balances(state: Shared) -> Result<Vec<fin_app::past_balances::PastBalance>, String> {
    lock(&state)?.past_balances()
}

#[tauri::command]
fn import_past_balances(
    state: Shared,
    text: String,
) -> Result<fin_app::past_balances::PastImport, String> {
    lock(&state)?.import_past_balances(&text)
}

#[tauri::command]
fn remove_past_balance(
    state: Shared,
    month: String,
) -> Result<Vec<fin_app::past_balances::PastBalance>, String> {
    lock(&state)?.remove_past_balance(&month)
}

/// The estate documents checklist and will worksheets.
#[tauri::command]
fn estate_documents(state: Shared) -> Result<fin_app::estate_docs::EstateDocs, String> {
    lock(&state)?.estate_documents()
}

#[tauri::command]
fn save_estate_documents(
    state: Shared,
    docs: fin_app::estate_docs::EstateDocs,
) -> Result<fin_app::estate_docs::EstateDocs, String> {
    lock(&state)?.save_estate_documents(docs)
}

#[tauri::command]
fn net_worth_history(
    state: Shared,
    months: u32,
) -> Result<Vec<fin_app::history::NetWorthPoint>, String> {
    lock(&state)?.net_worth_history(months)
}

#[tauri::command]
fn net_worth_series(
    state: Shared,
    grain: String,
    periods: u32,
    owner: Option<String>,
    side: Option<String>,
) -> Result<fin_app::net_worth::NetWorthSeries, String> {
    lock(&state)?.net_worth_series_str(&grain, periods, owner, side)
}

#[tauri::command]
fn withholding_check(
    state: Shared,
) -> Result<fin_app::withholding::WithholdingCheck, String> {
    lock(&state)?.withholding_check()
}

#[tauri::command]
fn forecast(state: Shared, months: u32) -> Result<fin_app::forecast::Forecast, String> {
    lock(&state)?.forecast(months)
}

#[tauri::command]
fn categories(
    state: Shared,
    day: String,
    grain: String,
    income: bool,
    side: Option<String>,
) -> Result<Vec<CategoryRow>, String> {
    lock(&state)?.side_categories_str(&day, &grain, income, side.as_deref())
}

use fin_plan::estimate::{estimate, TaxEstimate, TaxRequest};
use fin_plan::quickplan::{self, QuickPlanRequest, QuickPlanResult};

#[tauri::command]
fn gains_from_documents(state: Shared, year: i32) -> Result<fin_app::tax_docs::YearGains, String> {
    lock(&state)?.gains_from_documents(year)
}

#[tauri::command]
fn estimate_tax(req: TaxRequest) -> Result<TaxEstimate, String> {
    estimate(&req)
}

#[tauri::command]
async fn quick_plan(req: QuickPlanRequest) -> Result<QuickPlanResult, String> {
    // Monte Carlo is CPU work: keep it off the UI thread.
    tauri::async_runtime::spawn_blocking(move || quickplan::run(&req)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn app_info(app: tauri::AppHandle) -> serde_json::Value {
    // The version comes from the bundle (CI stamps it: the release number, or <next minor>.0-<build> for a nightly); the build number and commit
    // are baked in at compile time and read "dev" for a local build.
    serde_json::json!({
        "name": "Golden",
        "version": app.package_info().version.to_string(),
        "build": option_env!("GOLDEN_BUILD").unwrap_or("dev"),
        "commit": option_env!("GOLDEN_COMMIT").unwrap_or("dev"),
        "mode": "private",
    })
}

fn run_mcp() -> Result<(), String> {
    let stdin = std::io::stdin();
    let dir = fin_app::mcp::data_dir(std::env::consts::OS, "com.highturtle.golden", |k| std::env::var(k).ok());
    // When Golden can't serve data, the assistant still connects and each tool explains why,
    // which reads better in an assistant than a server that won't start.
    let unavailable = |why: &str| {
        fin_app::mcp::serve_unavailable(why, stdin.lock(), std::io::stdout()).map_err(|e| e.to_string())
    };
    let Some(dir) = dir else {
        return unavailable("Golden could not find its data folder on this computer.");
    };
    if !dir.join("golden.db").exists() {
        return unavailable("Golden has no data yet. Open the Golden app once and import a statement first.");
    }
    let db = match open_private(&dir.join("golden.db"), &OsKeyStore) {
        Ok(db) => db,
        Err(e) => return unavailable(&format!("Golden could not open its database: {e}")),
    };
    let app = Core::new(db).with_public_key(bundled_public_key());
    fin_app::mcp::serve(&app, stdin.lock(), std::io::stdout()).map_err(|e| e.to_string())
}

pub fn run() {
    // `golden --mcp` serves the read-only assistant protocol on stdin/stdout instead of opening
    // a window, using the same encrypted database as the app.
    if std::env::args().any(|a| a == "--mcp") {
        if let Err(e) = run_mcp() {
            eprintln!("golden --mcp: {e}");
            std::process::exit(1);
        }
        return;
    }
    // A crash at start-up (a panic) is written down too.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write_startup_note(&format!("Golden crashed: {info}"));
        default_hook(info);
    }));
    tauri::Builder::default()
        // Single instance comes first so a second launch (a golden:// link) is handed to the running copy.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            // The local log comes first so everything after it, including a failed start, is written down.
            let verbose = std::env::var("GOLDEN_LOG").map_or(false, |v| v == "debug");
            if let Err(e) = fin_log::init(&dir.join("Logs"), verbose) {
                eprintln!("could not start the log: {e}");
            }
            keychain::enable_resaving(&dir);
            let db = open_private(&dir.join("golden.db"), &OsKeyStore)?;
            let mut core = Core::new(db)
                .with_public_key(bundled_public_key())
                .with_library(Some(fin_app::library::golden_root(
                    app.path().document_dir().ok().as_deref(),
                    &dir,
                )));
            // Statements filed before the Golden folder existed move into it, once.
            if let Err(e) = core.adopt_old_statements(&fin_app::library::default_root(&dir)) {
                eprintln!("could not move earlier statements: {e}");
            }
            // Use the local language model for the what-if chat when one was set up.
            core.refresh_interpreter();
            // Read scans and photos in the document vault with the operating system's own OCR.
            core.set_ocr(fin_ocr::system_engine());
            // Turtle AI cloud is available to the router, but only used once the person chooses it.
            let cloud = std::sync::Arc::new(turtle_ai::TurtleCloud::new(&app.package_info().version.to_string()));
            core.set_cloud_backend(Some(cloud.clone()));
            app.manage(cloud);
            app.manage(Mutex::new(core));
            usage::start(app, &dir);
            updates::start(app);
            backups::start(app);
            household_sync::start(app);
            recap_notice::start(app);
            app.manage(bank::PendingLink::default());
            app.manage(std::sync::Arc::new(fin_ai::manager::DownloadState::default()));
            migrate_models(app.handle());
            attach_model(app.handle());
            deep_link::setup(app);
            // Look in the watched folder (if any) for new statements every few minutes.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let mut last_bank_sync = std::time::Instant::now();
                let mut tick: u64 = 0;
                loop {
                    // The Inbox is checked every 30 seconds so a scan shows up quickly; the
                    // other folders every five minutes.
                    std::thread::sleep(std::time::Duration::from_secs(30));
                    tick += 1;
                    let state = handle.state::<Mutex<Core>>();
                    {
                        let mut core = state.lock().unwrap_or_else(|e| e.into_inner());
                        // Each look that files or matches something refreshes the open screens.
                        let mut touched: &[&str] = &[];
                        if let Ok(Some(r)) = core.scan_inbox() {
                            if !r.filed.is_empty() || !r.failed.is_empty() {
                                touched = data_changes::BOOKS;
                            }
                        }
                        // AI runs since the last pass go into the usage log.
                        if core.ai_usage_pending() {
                            if let Err(e) = core.flush_ai_usage() {
                                log::warn!("could not save AI usage: {e}");
                            }
                        }
                        // Watched folders such as Downloads every minute.
                        if tick % 2 == 0 && core.scan_watched_folders().iter().any(|w| !w.filed.is_empty() || !w.failed.is_empty()) {
                            touched = data_changes::BOOKS;
                        }
                        if tick % 10 != 0 {
                            data_changes::emit(&handle, touched);
                            continue;
                        }
                        // And the receipts folder, which files and matches new receipts.
                        if let Ok(Some(r)) = core.scan_receipts() {
                            if r.added > 0 || r.matched > 0 {
                                touched = data_changes::BOOKS;
                            }
                        }
                        // Linked banks refresh about once a day while Golden is open.
                        if last_bank_sync.elapsed() >= std::time::Duration::from_secs(24 * 3600) {
                            last_bank_sync = std::time::Instant::now();
                            if bank::sync_quietly(&mut core) {
                                touched = data_changes::ALL;
                            }
                        }
                        data_changes::emit(&handle, touched);
                    };
                }
            });
            Ok(())
            })();
            // If Golden can't start, leave a note the person can send instead of closing silently.
            if let Err(e) = &result {
                write_startup_note(&format!("Golden could not start: {e}"));
            }
            result
        })
        .invoke_handler(logged(tauri::generate_handler![
            feedback::feedback_available,
            feedback::send_feedback,
            turtle_ai::ai_settings,
            turtle_ai::set_ai_settings,
            turtle_ai::ai_notice,
            turtle_ai::ai_cloud_status,
            bank::bank_items,
            logos::company_logos_on,
            logos::set_company_logos,
            logos::company_logo_images,
            logos::download_company_logos,
            bank::bank_connect,
            bank::bank_relink,
            bank::bank_finish_link,
            bank::bank_sync_all,
            bank::bank_set_paused,
            bank::bank_unlink,
            assistants::assistants_page,
            assistants::set_assistant_access,
            assistants::clear_assistant_log,
            assistants::add_to_claude_desktop,
            assistants::set_assistant_suggestions,
            assistants::pending_suggestions,
            assistants::decide_suggestion,
            household_sync::household_status,
            household_sync::choose_household_folder,
            household_sync::start_household,
            household_sync::new_household_invite,
            household_sync::join_household,
            household_sync::household_pending,
            household_sync::accept_household_partner,
            household_sync::household_sync_now,
            household_sync::household_conflicts,
            household_sync::settle_household_conflict,
            household_sync::set_account_visibility,
            household_sync::set_txn_private,
            household_sync::mine_yours_ours,
            household_sync::set_owner_budget,
            household_sync::leave_household,
            household_sync::remove_household_partner,
            backups::backup_overview,
            backups::set_backup_settings,
            backups::back_up_now,
            backups::choose_backup_folder,
            backups::open_backup_folder,
            updates::update_settings,
            updates::set_update_auto_check,
            updates::pending_update,
            updates::check_for_update,
            updates::install_update,
            estimate_tax,
            quick_plan,
            app_info,
            setup_progress,
            onboarding,
            set_onboarding_answer,
            finish_onboarding_stage,
            skip_onboarding,
            hide_onboarding,
            back_onboarding_stage,
            save_pay_source,
            remove_pay_source,
            add_paystub,
            set_onboarding_pay_name,
            model_settings,
            model_status,
            suggest_categories,
            explain_result,
            suggest_assumptions,
            ai_activity,
            ai_usage,
            clear_ai_usage,
            connections,
            erase_all_data,
            import_folder,
            watched_folder,
            watch_folder,
            watched_folders,
            add_watched_folder,
            update_watched_folder,
            remove_watched_folder,
            scan_watched_folders,
            choose_watch_folder,
            downloads_folder,
            filing_log,
            clear_filing_log,
            undo_statement_import,
            accounts_review,
            reread_statements,
            fix_filed_document,
            gains_from_documents,
            statement_corrections,
            forget_statement_correction,
            open_filed_document,
            watch_tip_due,
            watch_tip_shown,
            stop_watching,
            ask,
            list_scenarios,
            save_scenario,
            delete_scenario,
            rename_scenario,
            duplicate_scenario,
            move_scenario,
            compare_scenarios,
            make_plan,
            undoable_plan,
            undo_make_plan,
            plan_cards,
            new_plan,
            set_active_plan,
            viewed_plan,
            use_in_base,
            item_plans,
            set_item_plans,
            item_states,
            clear_ai_activity,
            start_model_download,
            model_progress,
            cancel_model_download,
            remove_model,
            set_model,
            import_statement,
            import_file,
            export_transactions,
            export_transactions_xlsx,
            export_backup,
            export_household_workbook,
            save_report,
            restore_backup,
            transactions,
            all_transactions,
            category_choices,
            budget_status,
            forecast,
            balance_sheet,
            withholding_check,
            net_worth_history,
            net_worth_series,
            start_progress,
            stop_progress,
            add_journal_entry,
            remove_journal_entry,
            progress,
            goals,
            set_goal,
            remove_goal,
            pay_down,
            set_pay_down_settings,
            insights,
            month_close_check,
            close_month,
            reopen_month,
            debt_plan,
            mortgage_offset,
            care_cost,
            os_notify,
            set_debt_terms,
            recurring,
            recurring_lines,
            line_sources,
            set_not_pay,
            set_lines_category,
            vault_open,
            set_opening_balance,
            set_amounts_reversed,
            read_paystub,
            read_ssa_statement,
            apply_ssa_statement,
            suggest_allocation,
            apply_paystub,
            set_budget,
            budget_fill,
            refine_plan,
            plan_check,
            keep_assumption,
            keep_all_assumptions,
            apply_budget_fill,
            budget_groups,
            budget_grid,
            set_budget_months,
            set_planned_income,
            set_budget_kind,
            category_list,
            weekly_recap,
            mark_recap_seen,
            set_account_group,
            options_summary,
            option_grants,
            save_option_grant,
            delete_option_grant,
            add_options_to_plan,
            receipt_folder,
            watch_receipts,
            stop_watching_receipts,
            save_pdf_report,
            yearly_returns,
            set_portfolio_year,
            remove_portfolio_year,
            suggested_added,
            delete_transactions,
            recently_deleted,
            restore_transaction,
            transaction_history,
            undo_history,
            merchant_lookalikes,
            merge_merchants,
            dismiss_lookalike,
            saved_views,
            dashboard_layout,
            save_dashboard_layout,
            spending_pace,
            save_view,
            delete_view,
            recap_notice::recap_notice,
            recap_notice::set_recap_notice,
            ask_changes,
            decide_ask_batch,
            add_category,
            rename_category,
            merge_category,
            set_category_hidden,
            set_category_group,
            set_category_parent,
            category_parents,
            move_category,
            category_overview,
            needs_wants,
            set_category_need,
            aca_estimate,
            stress_test,
            csv_preview,
            import_file_mapped,
            watch_lists,
            save_watch_lists,
            add_holding,
            add_manual_account,
            add_debt,
            add_mortgage,
            mortgage_details,
            mortgage_summary,
            preview_mortgage,
            set_mortgage,
            mortgage_homes,
            read_mortgage_statement,
            mortgage_tax_year,
            estimate_value,
            cancel_marks,
            set_cancel_mark,
            set_budget_rollover,
            set_category,
            undo_category,
            set_note_tags,
            smart_rules,
            save_smart_rule,
            delete_smart_rule,
            move_smart_rule,
            preview_smart_rule,
            apply_smart_rule,
            set_merchant_name,
            set_hidden,
            set_splits,
            library_folder,
            set_library_folder,
            household,
            save_household,
            family_timeline,
            estate_report,
            save_estate,
            survivor_outlook,
            save_survivor,
            student_loans_view,
            student_loan_candidates,
            set_pick,
            assumptions,
            run_plan,
            simulated_futures,
            simulated_future,
            plan_vs_actual,
            save_plan_vs_actual,
            plan_summary,
            interview_prefill,
            household_is_saved,
            plan_needs_setup,
            preview_household,
            safe_spend,
            retire_when,
            glide_path,
            save_glide_path,
            tax_law,
            save_tax_law,
            roth_explore,
            tax_plan_search,
            sepp,
            vault_add,
            vault_list,
            match_receipts,
            file_document,
            file_scan,
            open_golden_folder,
            open_scanner_app,
            list_scanners,
            scan_with_scanner,
            scanner_choice,
            scan_inbox,
            inbox_folder,
            match_bills,
            rename_biller,
            add_transaction,
            update_manual_transaction,
            link_bill,
            unlink_bill,
            link_receipt,
            unlink_receipt,
            vault_delete,
            vault_read_again,
            vault_export,
            export_plan_file,
            import_plan_file,
            holdings,
            save_holdings,
            parse_holdings,
            investment_checkup,
            harvest_plan,
            rsu_vest,
            espp_purchase,
            rent_vs_buy,
            daf_bunching,
            tax_by_rate,
            past_balances,
            import_past_balances,
            remove_past_balance,
            estate_documents,
            save_estate_documents,
            ss_explore,
            backtest,
            backtest_compare,
            bootstrap,
            whatif,
            keep_whatif,
            pricing,
            open_checkout,
            license_status,
            terms_acceptance,
            accept_terms,
            activate_license,
            accounts,
            cash_flow,
            business_enabled,
            set_business_enabled,
            set_account_side,
            set_txn_side,
            owner_choices,
            set_account_owner,
            set_txn_owner,
            set_split_owners,
            side_suggestions,
            schedule_c,
            schedule_c_lines,
            set_schedule_c_line,
            quarterly_estimate,
            plan_from_books,
            prior_year_tax,
            set_prior_year_tax,
            estimated_payments,
            add_estimated_payment,
            remove_estimated_payment,
            found_estimated_payments,
            use_books_spending,
            use_books_business,
            categories,
            client_log,
            log_folder,
            log_tail
        ]))
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Focused(true) = event {
                updates::focused(window.app_handle());
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Golden");
}
