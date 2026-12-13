//! Saving reports (HTML, or PDF through [`crate::pdf_report`]), tables (CSV) and data (JSON) the
//! UI has built.

use std::path::{Path, PathBuf};

const KINDS: [&str; 3] = ["html", "csv", "json"];

/// Write `content` into `dir` as `<stem>.<kind>`, numbering the name if it already exists.
/// The stem is reduced to letters, digits, spaces, `-` and `_`, so a name from the UI can't
/// point outside `dir`.
pub fn save_report(dir: &Path, stem: &str, kind: &str, content: &str) -> Result<PathBuf, String> {
    if !KINDS.contains(&kind) {
        return Err(format!("Reports can be saved as {}.", KINDS.join(", ")));
    }
    save_bytes(dir, stem, kind, content.as_bytes())
}

/// Write `bytes` into `dir` as `<stem>.<ext>` under the same naming rules as [`save_report`].
pub(crate) fn save_bytes(
    dir: &Path,
    stem: &str,
    ext: &str,
    bytes: &[u8],
) -> Result<PathBuf, String> {
    let clean: String = stem
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect();
    let clean = clean.trim();
    let clean = if clean.is_empty() {
        "golden-report"
    } else {
        clean
    };
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut path = dir.join(format!("{clean}.{ext}"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{clean} ({n}).{ext}"));
        n += 1;
    }
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    Ok(path)
}
