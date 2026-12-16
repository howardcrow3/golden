//! Recent filing: what was filed or imported lately and from where (the Inbox, a watched
//! folder, files added by hand, a scan), so the Documents screen can show what happened to a
//! download or scan even when it was filed in the background. Kept on this computer with the
//! rest of Golden's data; only the newest entries are kept.
use crate::inbox::FiledDoc;
use crate::App;
use serde::{Deserialize, Serialize};

const KEY: &str = "filing_log";
/// Entries kept; the oldest go first.
pub const MAX_ENTRIES: usize = 100;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilingEntry {
    /// Local time, "2026-12-16 09:15".
    pub at: String,
    /// Where it came from: "Inbox", a watched folder's name ("Downloads"), "Added", "Scan".
    pub source: String,
    /// The name it came with.
    pub original: String,
    /// The name Golden gave it.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: String,
    /// Where it was filed, relative to the Golden folder.
    #[serde(default)]
    pub filed_as: Option<String>,
    /// For a statement: the account and how many transactions were new or already in Golden.
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default)]
    pub added: usize,
    #[serde(default)]
    pub already: usize,
    /// The exact same file was filed before.
    #[serde(default)]
    pub duplicate: bool,
    #[serde(default)]
    pub note: Option<String>,
    /// Why it couldn't be filed (then nothing else is set).
    #[serde(default)]
    pub error: Option<String>,
}

fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M").to_string()
}

impl App {
    /// The newest first.
    pub fn filing_log(&self) -> Result<Vec<FilingEntry>, String> {
        let mut list: Vec<FilingEntry> = self
            .db
            .get_setting(KEY)
            .map_err(|e| e.to_string())?
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default();
        list.reverse();
        Ok(list)
    }

    /// Note what was filed (and what failed) from `source`. Nothing to note, nothing written.
    pub fn log_filing(&self, source: &str, filed: &[FiledDoc], failed: &[(String, String)]) {
        let at = now();
        let mut list = vec![];
        for d in filed {
            list.push(FilingEntry {
                at: at.clone(),
                source: source.to_string(),
                original: d.original.clone(),
                name: d.name.clone(),
                kind: d.kind.clone(),
                filed_as: d.filed_as.clone(),
                account: d.imported.as_ref().map(|r| r.account.clone()),
                added: d.imported.as_ref().map_or(0, |r| r.added),
                already: d.imported.as_ref().map_or(0, |r| r.skipped_duplicates),
                duplicate: d.duplicate,
                note: d.note.clone(),
                error: None,
            });
        }
        for (name, why) in failed {
            list.push(FilingEntry {
                at: at.clone(),
                source: source.to_string(),
                original: name.clone(),
                error: Some(why.clone()),
                ..FilingEntry::default()
            });
        }
        self.push_entries(list);
    }

    /// Note a statement imported by hand into a chosen account.
    pub fn log_import(&self, source: &str, original: &str, r: &crate::ImportReport) {
        let name = r
            .filed_as
            .as_deref()
            .and_then(|f| f.rsplit('/').next())
            .unwrap_or(original)
            .to_string();
        self.push_entries(vec![FilingEntry {
            at: now(),
            source: source.to_string(),
            original: original.to_string(),
            name,
            kind: "Bank statement".into(),
            filed_as: r.filed_as.clone(),
            account: Some(r.account.clone()),
            added: r.added,
            already: r.skipped_duplicates,
            ..FilingEntry::default()
        }]);
    }

    fn push_entries(&self, new: Vec<FilingEntry>) {
        if new.is_empty() {
            return;
        }
        let mut list: Vec<FilingEntry> = self
            .db
            .get_setting(KEY)
            .ok()
            .flatten()
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default();
        list.extend(new);
        if list.len() > MAX_ENTRIES {
            let drop = list.len() - MAX_ENTRIES;
            list.drain(..drop);
        }
        if let Ok(j) = serde_json::to_string(&list) {
            let _ = self.db.set_setting(KEY, &j);
        }
    }

    pub fn clear_filing_log(&self) -> Result<(), String> {
        self.db.set_setting(KEY, "").map_err(|e| e.to_string())
    }
}
