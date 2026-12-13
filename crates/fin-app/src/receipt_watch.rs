//! A receipts folder (TXN-09): save or scan a receipt into it and Golden files it in the vault
//! and matches it to the charge it paid for, with no upload step. Golden checks the folder every
//! few minutes while open. The files stay where they are; each one is taken once (by content),
//! so renaming or copying a receipt doesn't file it twice, and matching never adds an expense
//! (see [`crate::receipts`]).
use crate::App;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

const KEY: &str = "receipt_folder";
const SEEN: &str = "receipt_folder_seen";
/// Fingerprints kept; the oldest are dropped past this.
const MAX_SEEN: usize = 20_000;
/// Files taken in one look, so a huge folder can't hold the app up.
const PER_SCAN: usize = 20;
const TYPES: [&str; 9] = [
    "pdf", "jpg", "jpeg", "png", "heic", "heif", "tif", "tiff", "txt",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptFolder {
    pub path: String,
    /// When it was last looked at, and what was found then.
    #[serde(default)]
    pub last_scan: Option<String>,
    #[serde(default)]
    pub last_added: usize,
    #[serde(default)]
    pub last_matched: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptScan {
    /// New receipts filed in the vault.
    pub added: usize,
    /// Of all unlinked receipts, how many were matched to a charge on this look.
    pub matched: usize,
    /// Files that couldn't be read or were too big.
    pub skipped: Vec<String>,
    /// More files are waiting for the next look.
    pub more: bool,
}

fn fingerprint(bytes: &[u8]) -> String {
    let d = Sha256::digest(bytes);
    d.iter().take(16).map(|b| format!("{b:02x}")).collect()
}

impl App {
    pub fn receipt_folder(&self) -> Result<Option<ReceiptFolder>, String> {
        match self.db.get_setting(KEY).map_err(|e| e.to_string())? {
            Some(j) if !j.is_empty() => Ok(serde_json::from_str(&j).ok()),
            _ => Ok(None),
        }
    }

    fn store_folder(&self, f: &ReceiptFolder) -> Result<(), String> {
        self.db
            .set_setting(KEY, &serde_json::to_string(f).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())
    }

    fn seen(&self) -> Result<Vec<String>, String> {
        Ok(self
            .db
            .get_setting(SEEN)
            .map_err(|e| e.to_string())?
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default())
    }

    /// Watch `path` for receipts. The folder must exist; it is looked at straight away.
    pub fn watch_receipts(&self, path: &str) -> Result<ReceiptScan, String> {
        self.require_edit()?;
        let path = path.trim();
        if path.is_empty() || !Path::new(path).is_dir() {
            return Err("That folder doesn't exist.".into());
        }
        if let Some(statements) = self.watched_folder()? {
            if Path::new(&statements.path) == Path::new(path) {
                return Err(
                    "That's your statements folder. Use a separate folder for receipts.".into(),
                );
            }
        }
        self.store_folder(&ReceiptFolder {
            path: path.to_string(),
            last_scan: None,
            last_added: 0,
            last_matched: 0,
        })?;
        self.scan_receipts()?
            .ok_or_else(|| "The folder couldn't be read.".to_string())
    }

    pub fn stop_watching_receipts(&self) -> Result<(), String> {
        self.db.set_setting(KEY, "").map_err(|e| e.to_string())
    }

    /// File anything new in the receipts folder and match receipts to charges. `Ok(None)` when
    /// no folder is set, it has gone, or editing is locked, so a timer can call it quietly.
    pub fn scan_receipts(&self) -> Result<Option<ReceiptScan>, String> {
        let Some(mut folder) = self.receipt_folder()? else {
            return Ok(None);
        };
        if self.require_edit().is_err() {
            return Ok(None);
        }
        let Ok(entries) = std::fs::read_dir(&folder.path) else {
            return Ok(None);
        };
        let mut files: Vec<std::path::PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| TYPES.contains(&e.to_ascii_lowercase().as_str()))
            })
            .filter(|p| {
                // Leave hidden and half-written files (".~lock", "x.part") alone.
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| !n.starts_with('.') && !n.starts_with('~'))
            })
            .collect();
        files.sort();
        let mut seen = self.seen()?;
        let known: std::collections::HashSet<String> = seen.iter().cloned().collect();
        let mut scan = ReceiptScan::default();
        for p in files {
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("receipt")
                .to_string();
            let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0) as usize;
            if size == 0 {
                continue;
            }
            if size > crate::vault::MAX_BYTES {
                scan.skipped.push(format!("{name} (over 25 MB)"));
                continue;
            }
            let Ok(bytes) = std::fs::read(&p) else {
                scan.skipped.push(name);
                continue;
            };
            let fp = fingerprint(&bytes);
            if known.contains(&fp) || seen.contains(&fp) {
                continue;
            }
            if scan.added >= PER_SCAN {
                scan.more = true;
                break;
            }
            match self.vault_add_as(&name, &bytes, Some("Receipt")) {
                Ok(_) => {
                    scan.added += 1;
                    seen.push(fp);
                }
                Err(_) => scan.skipped.push(name),
            }
        }
        if seen.len() > MAX_SEEN {
            let drop = seen.len() - MAX_SEEN;
            seen.drain(..drop);
        }
        self.db
            .set_setting(
                SEEN,
                &serde_json::to_string(&seen).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
        if scan.added > 0 {
            scan.matched = self.match_receipts()?.auto_linked;
        }
        folder.last_scan = Some((self.clock)().format("%Y-%m-%d").to_string());
        folder.last_added = scan.added;
        folder.last_matched = scan.matched;
        self.store_folder(&folder)?;
        Ok(Some(scan))
    }
}
