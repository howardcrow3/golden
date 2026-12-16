//! Watched folders (such as Downloads): Golden looks in each one now and then and files and
//! imports the bills and statements saved there, so downloading a statement is all it takes.
//! Each folder is set up on its own:
//!
//! - **copy** (the default) leaves the original where it is; **move** takes it out of the
//!   watched folder once it is safely in the Golden folder;
//! - **only statements and bills** (the default) leaves everything that reads as none of
//!   Golden's kinds (a manual, a ticket, a holiday photo) alone; turned off, every PDF or
//!   picture is kept in the vault and filed under Other;
//! - **paused** skips the folder until it is resumed.
//!
//! Everything goes through the same pipeline as the Inbox (see [`crate::inbox`]), so the same
//! duplicate checks apply and nothing is counted twice. Each file is looked at once.
use crate::folder::FolderReport;
use crate::inbox::FiledDoc;
use crate::App;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The single folder older versions watched; moved into [`LIST`] on first read.
const OLD_KEY: &str = "watched_folder";
const LIST: &str = "watched_folders";
/// Files already looked at, by content.
const SEEN: &str = "watched_docs_seen";
/// Files already looked at, by name, size and change time, so a big Downloads folder isn't
/// read again on every look.
const STAMPS: &str = "watched_docs_stamps";
const MAX_SEEN: usize = 20_000;
/// Files taken from one folder in one look.
const PER_SCAN: usize = 20;
/// A file changed in the last few seconds may still be downloading.
const SETTLE_SECS: u64 = 5;
const DOC_TYPES: [&str; 8] = ["pdf", "jpg", "jpeg", "png", "heic", "heif", "tif", "tiff"];
const DATA_TYPES: [&str; 3] = ["ofx", "qfx", "csv"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WatchMode {
    /// Leave the original where it is.
    #[default]
    Copy,
    /// Take the original out of the watched folder once it is filed.
    Move,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchedFolder {
    pub path: String,
    #[serde(default)]
    pub mode: WatchMode,
    /// Only bills, statements, tax forms, paystubs and receipts.
    #[serde(default = "yes")]
    pub only_financial: bool,
    #[serde(default)]
    pub paused: bool,
    /// Account for CSV files, which don't say which account they're from. Empty: CSV files
    /// are left alone.
    #[serde(default)]
    pub account: String,
    #[serde(default)]
    pub kind: String,
    /// When it was last looked at (local time, "2026-12-16 09:15"), and how many documents
    /// were filed from it then.
    #[serde(default)]
    pub last_scan: Option<String>,
    #[serde(default)]
    pub last_filed: usize,
}

impl WatchedFolder {
    pub fn new(path: &str) -> Self {
        WatchedFolder {
            path: path.to_string(),
            mode: WatchMode::Copy,
            only_financial: true,
            paused: false,
            account: String::new(),
            kind: "checking".into(),
            last_scan: None,
            last_filed: 0,
        }
    }
}

/// What one look at a watched folder did.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchScan {
    pub path: String,
    pub filed: Vec<FiledDoc>,
    /// Files that looked like statements but couldn't be filed, with the reason.
    pub failed: Vec<(String, String)>,
    /// More files are waiting for the next look.
    pub more: bool,
}

/// The single watched folder of older versions, kept for callers that still use it.
pub type Watch = WatchedFolder;

fn now_stamp() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M").to_string()
}

fn same_folder(a: &Path, b: &Path) -> bool {
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    canon(a) == canon(b)
}

fn inside(child: &Path, parent: &Path) -> bool {
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    canon(child).starts_with(canon(parent))
}

fn stamp_of(p: &Path) -> Option<String> {
    let m = std::fs::metadata(p).ok()?;
    let modified = m
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some(format!("{}|{}|{modified}", p.display(), m.len()))
}

/// Setting: the tip about watching folders was shown after the first statement import.
const WATCH_TIP: &str = "watch_tip_shown";

impl App {
    /// After the first statement comes in: whether to tell the person once that Golden can
    /// watch a folder (such as Downloads) and import statements by itself. Never again once
    /// shown, and not at all when a folder is already watched.
    pub fn watch_tip_due(&self) -> Result<bool, String> {
        let shown = self
            .db
            .get_setting(WATCH_TIP)
            .map_err(|e| e.to_string())?
            .is_some_and(|v| !v.is_empty());
        Ok(!shown && self.watched_folders()?.is_empty())
    }

    /// The tip was shown; it won't come back.
    pub fn watch_tip_shown(&self) -> Result<(), String> {
        self.db
            .set_setting(WATCH_TIP, "1")
            .map_err(|e| e.to_string())
    }

    /// Every watched folder, in the order they were added.
    pub fn watched_folders(&self) -> Result<Vec<WatchedFolder>, String> {
        if let Some(j) = self.db.get_setting(LIST).map_err(|e| e.to_string())? {
            if !j.is_empty() {
                return Ok(serde_json::from_str(&j).unwrap_or_default());
            }
        }
        // An older version's single folder becomes the first of the list.
        match self.db.get_setting(OLD_KEY).map_err(|e| e.to_string())? {
            Some(j) if !j.is_empty() => {
                let old: Option<WatchedFolder> = serde_json::from_str(&j).ok();
                Ok(old.into_iter().collect())
            }
            _ => Ok(vec![]),
        }
    }

    fn store_watched(&self, list: &[WatchedFolder]) -> Result<(), String> {
        self.db
            .set_setting(
                LIST,
                &serde_json::to_string(list).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
        self.db.set_setting(OLD_KEY, "").map_err(|e| e.to_string())
    }

    /// Start watching `path` (it must exist now). The Golden folder itself, or a folder inside
    /// it, can't be watched: Golden files into it.
    pub fn add_watched_folder(
        &self,
        path: &str,
        mode: WatchMode,
        only_financial: bool,
    ) -> Result<Vec<WatchedFolder>, String> {
        self.require_edit()?;
        let path = path.trim();
        if path.is_empty() || !Path::new(path).is_dir() {
            return Err("That folder doesn't exist.".into());
        }
        if let Some(root) = self.library_root() {
            if inside(Path::new(path), root) {
                return Err(
                    "That's inside your Golden folder, where Golden files things. Use its Inbox instead, which Golden already checks.".into(),
                );
            }
        }
        let mut list = self.watched_folders()?;
        if list
            .iter()
            .any(|w| same_folder(Path::new(&w.path), Path::new(path)))
        {
            return Err("Golden already watches that folder.".into());
        }
        let mut w = WatchedFolder::new(path);
        w.mode = mode;
        w.only_financial = only_financial;
        list.push(w);
        self.store_watched(&list)?;
        Ok(list)
    }

    /// Change how a watched folder is handled (copy or move, what is picked up, paused, the
    /// account for CSV files). Its path names it; the path itself can't change.
    pub fn update_watched_folder(
        &self,
        changed: &WatchedFolder,
    ) -> Result<Vec<WatchedFolder>, String> {
        self.require_edit()?;
        let mut list = self.watched_folders()?;
        let Some(w) = list.iter_mut().find(|w| w.path == changed.path) else {
            return Err("Golden doesn't watch that folder.".into());
        };
        w.mode = changed.mode;
        w.only_financial = changed.only_financial;
        w.paused = changed.paused;
        w.account = changed.account.trim().to_string();
        if !changed.kind.is_empty() {
            w.kind = changed.kind.clone();
        }
        self.store_watched(&list)?;
        Ok(list)
    }

    /// Stop watching a folder. Files already filed from it stay filed.
    pub fn remove_watched_folder(&self, path: &str) -> Result<Vec<WatchedFolder>, String> {
        let mut list = self.watched_folders()?;
        list.retain(|w| w.path != path);
        self.store_watched(&list)?;
        Ok(list)
    }

    /// Look in every watched folder that isn't paused. Folders that have gone are skipped, and
    /// nothing happens while editing is locked, so a timer can call this quietly.
    pub fn scan_watched_folders(&mut self) -> Vec<WatchScan> {
        if self.require_edit().is_err() {
            return vec![];
        }
        let Ok(mut list) = self.watched_folders() else {
            return vec![];
        };
        let mut out = vec![];
        for w in list.iter_mut().filter(|w| !w.paused) {
            if !Path::new(&w.path).is_dir() {
                continue;
            }
            let scan = self.scan_one_watched(w, SETTLE_SECS);
            w.last_scan = Some(now_stamp());
            w.last_filed = scan.filed.iter().filter(|d| !d.duplicate).count();
            let label = Path::new(&w.path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| w.path.clone());
            self.log_filing(&label, &scan.filed, &scan.failed);
            out.push(scan);
        }
        let _ = self.store_watched(&list);
        out
    }

    /// One look at one folder. `settle`: files changed in the last few seconds are left for the
    /// next look (0 in tests).
    pub fn scan_one_watched(&mut self, w: &WatchedFolder, settle: u64) -> WatchScan {
        let mut scan = WatchScan {
            path: w.path.clone(),
            ..WatchScan::default()
        };
        let Ok(entries) = std::fs::read_dir(&w.path) else {
            return scan;
        };
        let load = |key: &str| -> Vec<String> {
            self.db
                .get_setting(key)
                .ok()
                .flatten()
                .and_then(|j| serde_json::from_str(&j).ok())
                .unwrap_or_default()
        };
        let mut seen = load(SEEN);
        let mut stamps = load(STAMPS);
        let known_stamps: std::collections::HashSet<String> = stamps.iter().cloned().collect();
        let now = std::time::SystemTime::now();
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .filter(|p| {
                p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                    let e = e.to_ascii_lowercase();
                    DOC_TYPES.contains(&e.as_str()) || DATA_TYPES.contains(&e.as_str())
                })
            })
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| !n.starts_with('.') && !n.starts_with('~'))
            })
            .filter(|p| {
                settle == 0
                    || std::fs::metadata(p)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|m| now.duration_since(m).ok())
                        .is_some_and(|age| age.as_secs() >= settle)
            })
            .collect();
        files.sort();
        let mut looked = 0;
        for p in files {
            let stamp = stamp_of(&p);
            if stamp.as_ref().is_some_and(|s| known_stamps.contains(s)) {
                continue;
            }
            let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0) as usize;
            if size == 0 || size > crate::vault::MAX_BYTES {
                continue;
            }
            let Ok(bytes) = std::fs::read(&p) else {
                continue;
            };
            let fp = crate::folder::file_hash(&bytes);
            // Copied files are looked at once by content. A moved folder should end up empty
            // of what Golden filed, so a second download of a filed bill still goes through
            // (it comes back as already filed, and is taken away).
            if seen.contains(&fp) && w.mode == WatchMode::Copy {
                stamps.extend(stamp);
                continue;
            }
            if looked >= PER_SCAN {
                scan.more = true;
                break;
            }
            looked += 1;
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            let ext = p
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            let result: Result<Option<Vec<FiledDoc>>, String> = if ext == "csv" {
                if w.account.trim().is_empty() {
                    // A CSV doesn't say which account it's from: without one set, leave it.
                    Ok(None)
                } else if self.file_already_imported(&bytes) {
                    Ok(None)
                } else {
                    self.import_file(&name, &bytes, w.account.trim(), &w.kind)
                        .map(|r| {
                            Some(vec![FiledDoc {
                                original: name.clone(),
                                name: r
                                    .filed_as
                                    .as_deref()
                                    .and_then(|f| f.rsplit('/').next())
                                    .unwrap_or(&name)
                                    .to_string(),
                                kind: "Bank statement".into(),
                                filed_as: r.filed_as.clone(),
                                document_id: None,
                                imported: Some(r),
                                duplicate: false,
                                note: None,
                                pages: None,
                                split_from: None,
                                split_count: None,
                                changes: None,
                            }])
                        })
                }
            } else {
                self.file_watched_document(&name, &bytes, w.only_financial)
            };
            if !seen.contains(&fp) {
                seen.push(fp);
            }
            stamps.extend(stamp);
            match result {
                Ok(Some(docs)) => {
                    if w.mode == WatchMode::Move
                        && docs.iter().all(|d| d.filed_as.is_some() || d.duplicate)
                    {
                        let _ = std::fs::remove_file(&p);
                    }
                    scan.filed.extend(docs);
                }
                Ok(None) => {}
                Err(e) => {
                    // Something that isn't a statement failing to read is no news; a CSV, OFX
                    // or a document Golden recognised is.
                    if !w.only_financial || DATA_TYPES.contains(&ext.as_str()) {
                        scan.failed.push((name, e));
                    }
                }
            }
        }
        for (key, mut list) in [(SEEN, seen), (STAMPS, stamps)] {
            if list.len() > MAX_SEEN {
                let drop = list.len() - MAX_SEEN;
                list.drain(..drop);
            }
            if let Ok(j) = serde_json::to_string(&list) {
                let _ = self.db.set_setting(key, &j);
            }
        }
        scan
    }

    // --- The single watched folder of older versions ---

    /// The first watched folder.
    pub fn watched_folder(&self) -> Result<Option<WatchedFolder>, String> {
        Ok(self.watched_folders()?.into_iter().next())
    }

    /// Watch `path`, with `account` for CSV files there. Already watched: its CSV account is
    /// updated.
    pub fn watch_folder(
        &self,
        path: &str,
        account: &str,
        kind: &str,
    ) -> Result<WatchedFolder, String> {
        self.require_edit()?;
        let trimmed = path.trim();
        let existing = self
            .watched_folders()?
            .into_iter()
            .find(|w| !trimmed.is_empty() && same_folder(Path::new(&w.path), Path::new(trimmed)));
        let mut w = match existing {
            Some(w) => w,
            None => {
                let list = self.add_watched_folder(trimmed, WatchMode::Copy, true)?;
                list.into_iter().last().expect("just added")
            }
        };
        w.account = account.trim().to_string();
        w.kind = kind.to_string();
        self.update_watched_folder(&w)?;
        Ok(w)
    }

    /// Stop watching every folder.
    pub fn stop_watching(&self) -> Result<(), String> {
        self.store_watched(&[])
    }

    /// Look in every watched folder now, ignoring the settle time. `None` when nothing is
    /// watched, every folder has gone, or editing is locked.
    pub fn scan_watched(&mut self) -> Option<FolderReport> {
        let list = self.watched_folders().ok()?;
        if self.require_edit().is_err() {
            return None;
        }
        let live: Vec<_> = list
            .into_iter()
            .filter(|w| !w.paused && Path::new(&w.path).is_dir())
            .collect();
        if live.is_empty() {
            return None;
        }
        let mut report = FolderReport {
            found: 0,
            already_imported: 0,
            imported: vec![],
            failed: vec![],
        };
        for w in live {
            let scan = self.scan_one_watched(&w, 0);
            for d in scan.filed {
                report.found += 1;
                if d.duplicate
                    || d.imported
                        .as_ref()
                        .is_some_and(|r| r.added == 0 && r.skipped_duplicates > 0)
                {
                    report.already_imported += 1;
                }
                if let Some(r) = d.imported {
                    if r.added > 0 {
                        report.imported.push(r);
                    }
                }
            }
            for (name, error) in scan.failed {
                report.found += 1;
                report
                    .failed
                    .push(crate::folder::FolderFailure { name, error });
            }
        }
        Some(report)
    }
}
