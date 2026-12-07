//! Scheduled database backups: settings, Back up now, the schedule, catch-up and retention.
use chrono::{NaiveDate, NaiveDateTime};
use fin_app::db_backup::{default_folder, naming, Frequency};
use fin_app::App;
use std::path::Path;
use turtle_backup::BackupSettings;

fn at(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
}

const CSV: &str =
    "Date,Description,Amount\n10/01/2026,ACME PAYROLL,5000.00\n10/06/2026,GROCER,-10.50\n";

fn loaded() -> App {
    let mut app = App::in_memory()
        .unwrap()
        .with_clock(|| NaiveDate::from_ymd_opt(2026, 12, 9).unwrap());
    app.import_statement(CSV.as_bytes(), "Checking", "checking")
        .unwrap();
    app
}

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|r| {
            r.map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

#[test]
fn defaults_are_weekly_sunday_2am_keep_10_in_the_app_folder() {
    let app = loaded();
    let data = tempfile::tempdir().unwrap();
    let o = app
        .backup_overview(&default_folder(data.path()), at("2026-12-09 15:00"))
        .unwrap();
    assert_eq!(o.settings.frequency, Frequency::Weekly);
    assert_eq!((o.settings.weekday, o.settings.hour), (0, 2));
    assert_eq!(o.settings.keep, 10);
    assert_eq!(o.folder, data.path().join("Backups").to_string_lossy());
    assert_eq!(o.next_run, Some(at("2026-12-13 02:00")));
    assert_eq!(o.status.last_success, None);
    assert!(o.backups.is_empty());
}

#[test]
fn back_up_now_writes_a_database_that_holds_everything() {
    let app = loaded();
    let data = tempfile::tempdir().unwrap();
    let folder = default_folder(data.path());
    let o = app.back_up_now(&folder, at("2026-12-09 15:00")).unwrap();
    assert_eq!(files(&folder), ["golden-backup-2026-12-09-150000.db"]);
    assert_eq!(o.status.last_success, Some(at("2026-12-09 15:00")));
    assert_eq!(o.status.last_error, None);
    assert!(o.status.last_bytes.unwrap() > 0);
    assert_eq!(o.backups.len(), 1);
    let copy = fin_db::Db::open(folder.join("golden-backup-2026-12-09-150000.db")).unwrap();
    assert_eq!(copy.txn_count().unwrap(), 2);
}

#[test]
fn the_schedule_runs_once_when_due_and_catches_up_a_missed_week() {
    let app = loaded();
    let data = tempfile::tempdir().unwrap();
    let folder = default_folder(data.path());
    // First look on a Wednesday: the first backup is the coming Sunday.
    app.backup_overview(&folder, at("2026-12-09 15:00"))
        .unwrap();
    assert!(app
        .run_due_backup(&folder, at("2026-12-09 15:01"))
        .is_none());
    assert!(app
        .run_due_backup(&folder, at("2026-12-13 01:59"))
        .is_none());
    assert!(app
        .run_due_backup(&folder, at("2026-12-13 02:00"))
        .unwrap()
        .is_ok());
    assert!(app
        .run_due_backup(&folder, at("2026-12-13 02:01"))
        .is_none());
    // The computer was off the next Sunday; it opens on Tuesday and backs up then, once.
    assert!(app
        .run_due_backup(&folder, at("2026-12-22 08:30"))
        .unwrap()
        .is_ok());
    assert!(app
        .run_due_backup(&folder, at("2026-12-22 08:31"))
        .is_none());
    assert_eq!(
        files(&folder),
        [
            "golden-backup-2026-12-13-020000.db",
            "golden-backup-2026-12-22-083000.db"
        ]
    );
}

#[test]
fn only_the_newest_are_kept() {
    let app = loaded();
    let data = tempfile::tempdir().unwrap();
    let folder = default_folder(data.path());
    let s = BackupSettings {
        keep: 2,
        ..Default::default()
    };
    app.set_backup_settings(s, &folder, at("2026-12-01 00:00"))
        .unwrap();
    for day in 1..=4 {
        app.back_up_now(&folder, at(&format!("2026-12-0{day} 12:00")))
            .unwrap();
    }
    assert_eq!(
        files(&folder),
        [
            "golden-backup-2026-12-03-120000.db",
            "golden-backup-2026-12-04-120000.db"
        ]
    );
}

#[test]
fn settings_are_saved_checked_and_go_to_the_chosen_folder() {
    let app = loaded();
    let data = tempfile::tempdir().unwrap();
    let chosen = tempfile::tempdir().unwrap();
    let s = BackupSettings {
        frequency: Frequency::Daily,
        hour: 23,
        folder: Some(chosen.path().to_string_lossy().to_string()),
        keep: 5,
        ..Default::default()
    };
    let o = app
        .set_backup_settings(
            s.clone(),
            &default_folder(data.path()),
            at("2026-12-09 15:00"),
        )
        .unwrap();
    assert_eq!(o.settings, s);
    assert_eq!(o.next_run, Some(at("2026-12-09 23:00")));
    assert_eq!(app.backup_settings().unwrap(), s);
    app.back_up_now(&default_folder(data.path()), at("2026-12-09 15:05"))
        .unwrap();
    assert_eq!(files(chosen.path()).len(), 1);
    assert!(files(&default_folder(data.path())).is_empty());
    // Bad values are refused with a reason and nothing changes.
    let err = app
        .set_backup_settings(
            BackupSettings {
                keep: 0,
                ..Default::default()
            },
            &default_folder(data.path()),
            at("2026-12-09 15:10"),
        )
        .unwrap_err();
    assert!(err.contains("Keep between"));
    let file = chosen.path().join("not-a-folder.txt");
    std::fs::write(&file, b"x").unwrap();
    let err = app
        .set_backup_settings(
            BackupSettings {
                folder: Some(file.to_string_lossy().to_string()),
                ..Default::default()
            },
            &default_folder(data.path()),
            at("2026-12-09 15:10"),
        )
        .unwrap_err();
    assert!(err.contains("is a file"));
    assert_eq!(app.backup_settings().unwrap(), s);
}

#[test]
fn turning_backups_off_stops_the_schedule_but_not_back_up_now() {
    let app = loaded();
    let data = tempfile::tempdir().unwrap();
    let folder = default_folder(data.path());
    let off = BackupSettings {
        frequency: Frequency::Off,
        ..Default::default()
    };
    let o = app
        .set_backup_settings(off, &folder, at("2026-12-01 00:00"))
        .unwrap();
    assert_eq!(o.next_run, None);
    assert!(app
        .run_due_backup(&folder, at("2027-03-01 00:00"))
        .is_none());
    assert!(app.back_up_now(&folder, at("2027-03-01 00:00")).is_ok());
}

#[test]
fn a_failed_backup_is_reported_and_retried_later() {
    let app = loaded();
    let data = tempfile::tempdir().unwrap();
    let blocker = data.path().join("blocked");
    std::fs::write(&blocker, b"x").unwrap();
    // The folder can't be made: a file is where its parent should be.
    let folder = blocker.join("Backups");
    app.backup_overview(&folder, at("2026-12-09 15:00"))
        .unwrap();
    let err = app
        .run_due_backup(&folder, at("2026-12-13 02:00"))
        .unwrap()
        .unwrap_err();
    assert!(err.contains("backup folder"), "{err}");
    let o = app
        .backup_overview(&folder, at("2026-12-13 02:10"))
        .unwrap();
    assert_eq!(o.status.last_attempt, Some(at("2026-12-13 02:00")));
    assert_eq!(o.status.last_success, None);
    assert!(o.status.last_error.is_some());
    assert!(
        app.run_due_backup(&folder, at("2026-12-13 02:30"))
            .is_none(),
        "waits before retrying"
    );
    assert!(app
        .run_due_backup(&folder, at("2026-12-13 03:00"))
        .is_some());
    // Back up now to a working folder clears the error.
    let good = default_folder(data.path());
    let o = app.back_up_now(&good, at("2026-12-13 03:05")).unwrap();
    assert_eq!(o.status.last_error, None);
}

#[test]
fn backups_work_after_the_trial_ends() {
    let app = App::in_memory()
        .unwrap()
        .with_clock(|| NaiveDate::from_ymd_opt(2030, 1, 1).unwrap());
    let data = tempfile::tempdir().unwrap();
    assert!(app
        .back_up_now(&default_folder(data.path()), at("2030-01-01 10:00"))
        .is_ok());
}

#[test]
fn a_cloud_synced_backup_folder_ends_private_mode() {
    let app = loaded();
    let data = tempfile::tempdir().unwrap();
    assert!(app.connections().unwrap().private);
    let dropbox = data.path().join("Dropbox").join("Golden");
    let s = BackupSettings {
        folder: Some(dropbox.to_string_lossy().to_string()),
        ..Default::default()
    };
    let o = app
        .set_backup_settings(s, &default_folder(data.path()), at("2026-12-09 15:00"))
        .unwrap();
    assert_eq!(o.cloud_service.as_deref(), Some("Dropbox"));
    let c = app.connections().unwrap();
    assert!(!c.private);
    let item = c
        .items
        .iter()
        .find(|i| i.name == "Backups in cloud storage")
        .unwrap();
    assert!(item.in_use);
    assert_eq!(item.host, "Dropbox");
    // Back to a local folder: private again.
    let local = BackupSettings {
        folder: Some(data.path().join("Local").to_string_lossy().to_string()),
        ..Default::default()
    };
    app.set_backup_settings(local, &default_folder(data.path()), at("2026-12-09 15:01"))
        .unwrap();
    assert!(app.connections().unwrap().private);
}

#[test]
fn backup_files_are_named_for_golden() {
    assert_eq!(
        naming().file_name(at("2026-12-06 02:00"), 1),
        "golden-backup-2026-12-06-020000.db"
    );
}

#[cfg(feature = "sqlcipher")]
#[test]
fn an_encrypted_database_backs_up_encrypted() {
    use fin_app::keystore::{open_private, KeyStore, MemoryKeyStore};
    let data = tempfile::tempdir().unwrap();
    let store = MemoryKeyStore::default();
    let db = open_private(&data.path().join("golden.db"), &store).unwrap();
    let mut app = App::new(db);
    app.import_statement(CSV.as_bytes(), "Checking", "checking")
        .unwrap();
    let folder = default_folder(data.path());
    let o = app.back_up_now(&folder, at("2026-12-09 15:00")).unwrap();
    let path = &o.backups[0].path;
    let bytes = std::fs::read(path).unwrap();
    assert!(
        !bytes.starts_with(b"SQLite format 3\0"),
        "the backup must stay encrypted"
    );
    assert!(!String::from_utf8_lossy(&bytes).contains("ACME PAYROLL"));
    let key = store.get().unwrap().unwrap();
    assert!(fin_db::Db::open_encrypted(path, "wrong").is_err());
    assert_eq!(
        fin_db::Db::open_encrypted(path, &key)
            .unwrap()
            .txn_count()
            .unwrap(),
        2
    );
}
