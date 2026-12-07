//! Scheduled database backups: an encrypted copy of the whole database, by default every Sunday
//! at 2 AM local time, keeping the 10 newest. The schedule, catch-up and retention come from the
//! shared `turtle-backup` crate; this module stores its settings and status in the database and
//! supplies the snapshot.
//!
//! Each backup is the database file itself, copied with `VACUUM INTO`, so it stays encrypted with
//! the key in this computer's keychain and opens only with it. Backups never leave the computer
//! unless the person picks a folder a cloud service syncs; the Privacy page lists that.
use crate::App;
use chrono::NaiveDateTime;
use std::path::Path;
use turtle_backup::{BackupOverview, BackupSettings, BackupStatus, Naming};

pub use turtle_backup::{cloud_service, Frequency};

pub const SETTINGS_KEY: &str = "backup.settings";
pub const STATUS_KEY: &str = "backup.status";

/// Backup files are `golden-backup-YYYY-MM-DD-HHMMSS.db`.
pub fn naming() -> Naming {
    Naming::new("golden", "db")
}

/// The default backup folder, inside Golden's own data folder (never synced by a cloud service).
pub fn default_folder(app_data_dir: &Path) -> std::path::PathBuf {
    app_data_dir.join("Backups")
}

impl App {
    pub fn backup_settings(&self) -> Result<BackupSettings, String> {
        let raw = self
            .db
            .get_setting(SETTINGS_KEY)
            .map_err(|e| e.to_string())?;
        Ok(BackupSettings::from_json(raw.as_deref()))
    }

    fn backup_status(&self, now: NaiveDateTime) -> Result<BackupStatus, String> {
        let raw = self.db.get_setting(STATUS_KEY).map_err(|e| e.to_string())?;
        let status = BackupStatus::from_json(raw.as_deref());
        if status.since.is_none() {
            // The first time: start counting now, so the first backup is the next scheduled one.
            let started = status.start(now);
            self.save_backup_status(&started)?;
            return Ok(started);
        }
        Ok(status)
    }

    fn save_backup_status(&self, status: &BackupStatus) -> Result<(), String> {
        self.db
            .set_setting(STATUS_KEY, &status.to_json())
            .map_err(|e| e.to_string())
    }

    /// Everything the Backups settings page shows.
    pub fn backup_overview(
        &self,
        default_folder: &Path,
        now: NaiveDateTime,
    ) -> Result<BackupOverview, String> {
        Ok(BackupOverview::build(
            self.backup_settings()?,
            self.backup_status(now)?,
            default_folder,
            &naming(),
            now,
        ))
    }

    /// Save new settings from the page. The schedule counts from now, so changing it doesn't
    /// set off a backup for a time that has already passed. Works in every licence state.
    pub fn set_backup_settings(
        &self,
        settings: BackupSettings,
        default_folder: &Path,
        now: NaiveDateTime,
    ) -> Result<BackupOverview, String> {
        let settings = settings.validated()?;
        if let Some(folder) = &settings.folder {
            let folder = Path::new(folder);
            if folder.exists() && !folder.is_dir() {
                return Err("That backup location is a file, not a folder.".into());
            }
        }
        self.db
            .set_setting(SETTINGS_KEY, &settings.to_json())
            .map_err(|e| e.to_string())?;
        let status = self.backup_status(now)?.restart(now);
        self.save_backup_status(&status)?;
        self.backup_overview(default_folder, now)
    }

    /// Back up now, whatever the schedule says, and record how it went.
    pub fn back_up_now(
        &self,
        default_folder: &Path,
        now: NaiveDateTime,
    ) -> Result<BackupOverview, String> {
        self.take_backup(default_folder, now)?;
        self.backup_overview(default_folder, now)
    }

    /// Run a scheduled backup if one is due, including one missed while the computer was off.
    /// Returns `None` when nothing was due, else how the backup went.
    pub fn run_due_backup(
        &self,
        default_folder: &Path,
        now: NaiveDateTime,
    ) -> Option<Result<turtle_backup::BackupOutcome, String>> {
        let settings = self.backup_settings().ok()?;
        let status = self.backup_status(now).ok()?;
        if !turtle_backup::is_due(&settings, &status, now) {
            return None;
        }
        Some(self.take_backup(default_folder, now))
    }

    fn take_backup(
        &self,
        default_folder: &Path,
        now: NaiveDateTime,
    ) -> Result<turtle_backup::BackupOutcome, String> {
        let settings = self.backup_settings()?;
        let status = self.backup_status(now)?;
        let folder = settings.folder_or(default_folder);
        let result = turtle_backup::run_backup(&folder, &naming(), now, settings.keep, |dest| {
            self.db.snapshot_to(dest).map_err(|e| e.to_string())
        });
        let status = match &result {
            Ok(outcome) => status.succeeded(now, outcome),
            Err(e) => status.failed(now, e),
        };
        self.save_backup_status(&status)?;
        result
    }

    /// True when backups go to a folder a cloud service syncs (and so leave this computer).
    pub fn backups_to_cloud(&self) -> Result<Option<&'static str>, String> {
        Ok(self
            .backup_settings()?
            .folder
            .and_then(|f| cloud_service(Path::new(&f))))
    }
}
