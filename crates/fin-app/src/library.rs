//! Files the original statement into the library folder, named and sorted by what it contains.
use fin_ingest::library::{file_name, folder, unique_path, StatementMeta};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn rel_string(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

/// Write `bytes` under `root` at the library path for `meta`. If a file with identical content
/// is already filed under that name (or a numbered variant) nothing new is written. Returns the
/// path relative to `root`, with forward slashes.
pub fn file_statement(root: &Path, bytes: &[u8], meta: &StatementMeta) -> std::io::Result<String> {
    file_at(root, bytes, &folder(meta), &file_name(meta))
}

/// Write `bytes` under `root` as `dir_rel/name`. If a file with identical content is already
/// filed under that name (or a numbered variant) nothing new is written. Returns the path
/// relative to `root`, with forward slashes.
pub fn file_at(root: &Path, bytes: &[u8], dir_rel: &Path, name: &str) -> std::io::Result<String> {
    let dir = root.join(dir_rel);
    std::fs::create_dir_all(&dir)?;
    let mut existing = HashSet::new();
    for e in std::fs::read_dir(&dir)? {
        let e = e?;
        existing.insert(rel_string(&dir_rel.join(e.file_name())));
    }
    let first = dir_rel.join(name);
    // Identical content already filed under the first-choice name or a numbered variant?
    let stem = first
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    for name in &existing {
        let fname = name.rsplit('/').next().unwrap_or("");
        let same_family = fname.starts_with(&stem);
        if same_family
            && std::fs::read(root.join(name))
                .map(|b| b == bytes)
                .unwrap_or(false)
        {
            return Ok(name.clone());
        }
    }
    let rel = unique_path(first, &existing);
    std::fs::write(root.join(&rel), bytes)?;
    Ok(rel_string(&rel))
}

/// Where statements were filed before the Golden folder: `<app data>/Statements`.
pub fn default_root(app_data: &Path) -> PathBuf {
    app_data.join("Statements")
}

/// The Golden folder: `Documents/Golden`, or inside the app's data folder when the system has no
/// Documents folder.
pub fn golden_root(documents: Option<&Path>, app_data: &Path) -> PathBuf {
    match documents {
        Some(d) => d.join("Golden"),
        None => app_data.join("Golden"),
    }
}

/// Setting that records that statements filed before the Golden folder were moved into it.
const MOVED_KEY: &str = "library_moved";

/// From an old-style name ("2026-10 Chase Checking 4821 statement (2).csv"), the account it
/// was for ("Chase Checking").
fn account_from_old_name(name: &str) -> Option<String> {
    let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name);
    let (date, rest) = stem.split_once(' ')?;
    let ok_date = date.len() == 7 && date.as_bytes()[4] == b'-';
    if !ok_date {
        return None;
    }
    let rest = &rest[..rest.rfind(" statement")?];
    let mut words: Vec<&str> = rest.split_whitespace().collect();
    if words
        .last()
        .is_some_and(|w| w.len() == 4 && w.chars().all(|c| c.is_ascii_digit()))
    {
        words.pop();
    }
    // The kind may be part of the account's name or was added after it; the two can't be told
    // apart, so the whole thing names the folder ("Chase Checking", "Visa Credit card").
    let account = words.join(" ");
    (!account.is_empty()).then_some(account)
}

/// Move statements filed the old way (`<old>/<year>/<Kind>/<file>`) into the Golden folder's
/// `Statements/<account>/<year>/`, keeping each file's name. A file whose exact copy is already
/// there is just removed from the old place; a different file with the same name gets a number.
/// Anything that doesn't look like an old filing is left alone. Returns how many files moved.
pub fn move_old_statements(old: &Path, golden: &Path) -> std::io::Result<usize> {
    if !old.is_dir() || old == golden {
        return Ok(0);
    }
    let mut moved = 0;
    for year in std::fs::read_dir(old)?.flatten() {
        let ystr = year.file_name().to_string_lossy().to_string();
        if ystr.len() != 4 || !ystr.chars().all(|c| c.is_ascii_digit()) || !year.path().is_dir() {
            continue;
        }
        for kind in std::fs::read_dir(year.path())?.flatten() {
            if !kind.path().is_dir() {
                continue;
            }
            for f in std::fs::read_dir(kind.path())?.flatten() {
                let p = f.path();
                if !p.is_file() {
                    continue;
                }
                let name = f.file_name().to_string_lossy().to_string();
                let account = account_from_old_name(&name).unwrap_or_else(|| "Earlier".to_string());
                let dir_rel = PathBuf::from("Statements")
                    .join(clean_component(&account))
                    .join(&ystr);
                let dir = golden.join(&dir_rel);
                std::fs::create_dir_all(&dir)?;
                let bytes = std::fs::read(&p)?;
                let target = dir.join(&name);
                if target.exists() {
                    if std::fs::read(&target)? == bytes {
                        std::fs::remove_file(&p)?;
                        moved += 1;
                        continue;
                    }
                    let mut existing = HashSet::new();
                    for e in std::fs::read_dir(&dir)?.flatten() {
                        existing.insert(rel_string(&dir_rel.join(e.file_name())));
                    }
                    let rel = unique_path(dir_rel.join(&name), &existing);
                    std::fs::write(golden.join(&rel), &bytes)?;
                } else {
                    std::fs::write(&target, &bytes)?;
                }
                std::fs::remove_file(&p)?;
                moved += 1;
            }
            let _ = std::fs::remove_dir(kind.path());
        }
        let _ = std::fs::remove_dir(year.path());
    }
    let _ = std::fs::remove_dir(old);
    Ok(moved)
}

/// A single folder name: no path separators, no "..".
fn clean_component(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let t = t
        .split_whitespace()
        .filter(|w| !w.chars().all(|c| c == '.'))
        .collect::<Vec<_>>()
        .join(" ");
    if t.is_empty() {
        "Other".into()
    } else {
        t
    }
}

/// Setting that holds the folder the person chose.
pub const FOLDER_KEY: &str = "library_folder";

impl crate::App {
    /// Once, when the person hasn't chosen their own folder: move statements filed in the old
    /// place (`old`) into the Golden folder. Returns how many files moved.
    pub fn adopt_old_statements(&self, old: &Path) -> Result<usize, String> {
        let (Some(root), Some(default)) = (&self.library_root, &self.library_default) else {
            return Ok(0);
        };
        if root != default {
            return Ok(0);
        }
        if self
            .db
            .get_setting(MOVED_KEY)
            .map_err(|e| e.to_string())?
            .as_deref()
            == Some("1")
        {
            return Ok(0);
        }
        let n = move_old_statements(old, root).map_err(|e| e.to_string())?;
        self.db
            .set_setting(MOVED_KEY, "1")
            .map_err(|e| e.to_string())?;
        Ok(n)
    }

    /// Choose the Golden folder, where statements, bills and other documents are filed. An empty path goes back to the default folder.
    /// The folder is created if needed and must be writable. Files already filed stay where
    /// they are; only new imports go to the new folder.
    pub fn set_library_folder(&mut self, path: &str) -> Result<String, String> {
        self.require_edit()?;
        let path = path.trim();
        if path.is_empty() {
            self.db
                .set_setting(FOLDER_KEY, "")
                .map_err(|e| e.to_string())?;
            self.library_root = self.library_default.clone();
            return Ok(self
                .library_root
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default());
        }
        let p = Path::new(path);
        if !p.is_absolute() {
            return Err("Enter the full path of the folder, for example /Users/you/Documents/Golden or C:\\Users\\you\\Documents\\Golden.".into());
        }
        std::fs::create_dir_all(p).map_err(|e| format!("Couldn't use that folder: {e}"))?;
        let probe = p.join(".golden-write-test");
        std::fs::write(&probe, b"ok")
            .map_err(|e| format!("Golden can't write to that folder: {e}"))?;
        let _ = std::fs::remove_file(&probe);
        let canon = p.to_string_lossy().to_string();
        self.db
            .set_setting(FOLDER_KEY, &canon)
            .map_err(|e| e.to_string())?;
        self.library_root = Some(p.to_path_buf());
        Ok(canon)
    }
}
