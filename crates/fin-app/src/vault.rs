//! A vault for tax forms, statements and other papers. Files live inside the encrypted
//! database (never in a plain folder), Golden reads what it can from each one on this computer,
//! and nothing leaves it.
use crate::App;
use fin_db::documents::{DocRow, NewDoc};
use fin_ingest::docclass::recognise;
use serde::Deserialize;
use serde::Serialize;

/// Largest file the vault accepts.
pub const MAX_BYTES: usize = 25 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DocField {
    pub label: String,
    pub cents: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentRow {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub year: Option<i32>,
    pub added: String,
    pub size: i64,
    pub fields: Vec<DocField>,
    /// False when nothing could be read from the file.
    pub has_text: bool,
}

pub use fin_ingest::ocr::Ocr;

/// A photo or scan the system's text recognition can open: JPEG, PNG, TIFF, BMP, GIF, or the
/// HEIC/HEIF photos phones take.
fn is_picture(bytes: &[u8]) -> bool {
    let heif = bytes.len() >= 12
        && &bytes[4..8] == b"ftyp"
        && [
            &b"heic"[..],
            b"heix",
            b"hevc",
            b"heim",
            b"heis",
            b"mif1",
            b"msf1",
        ]
        .contains(&&bytes[8..12]);
    heif || [
        &[0xFF, 0xD8, 0xFF][..],
        &[0x89, b'P', b'N', b'G'],
        b"II*\0",
        b"MM\0*",
        b"BM",
        b"GIF8",
    ]
    .iter()
    .any(|m| bytes.starts_with(m))
}

fn read_pictures(ocr: &dyn Ocr, pictures: &[&[u8]]) -> String {
    pictures
        .iter()
        .filter_map(|p| ocr.read_image(p).ok())
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn text_of(bytes: &[u8], ocr: Option<&dyn Ocr>) -> String {
    if bytes.starts_with(b"%PDF") {
        if let Ok(text) = fin_ingest::pdf::extract_text(bytes) {
            return text;
        }
        // No text layer: a scan. Read the page pictures when an OCR engine is available.
        let Some(ocr) = ocr else {
            return String::new();
        };
        // JPEG pages as they are; Flate and fax-coded pages rewrapped as PNG and TIFF.
        let pictures = fin_ingest::scan::page_pictures(bytes);
        let refs: Vec<&[u8]> = pictures.iter().map(|j| j.as_slice()).collect();
        return read_pictures(ocr, &refs);
    }
    if is_picture(bytes) {
        return ocr.map(|o| read_pictures(o, &[bytes])).unwrap_or_default();
    }
    // Plain text, CSV and the like; other binary files have no readable text.
    match std::str::from_utf8(bytes) {
        Ok(s) if !s.contains('\0') => s.to_string(),
        _ => String::new(),
    }
}

pub(crate) struct Reading {
    pub kind: &'static str,
    pub year: Option<i32>,
    pub fields: String,
    pub body: String,
}

fn view(r: DocRow) -> DocumentRow {
    DocumentRow {
        id: r.id,
        name: r.name,
        kind: r.kind,
        year: r.year,
        added: r.added,
        size: r.size,
        fields: serde_json::from_str(&r.fields).unwrap_or_default(),
        has_text: r.has_text,
    }
}

impl App {
    /// Use the operating system's text recognition for scans and photos (or stop with `None`).
    pub fn set_ocr(&mut self, ocr: Option<std::sync::Arc<dyn Ocr>>) {
        self.ocr = ocr;
    }

    /// Put a file in the vault and read what it can. Returns the stored row.
    pub fn vault_add(&self, name: &str, bytes: &[u8]) -> Result<DocumentRow, String> {
        self.vault_add_as(name, bytes, None)
    }

    /// Like [`App::vault_add`], but filed as `kind` whatever the text looks like (a file from
    /// the receipts folder is a receipt even when its photo reads poorly).
    pub(crate) fn vault_add_as(
        &self,
        name: &str,
        bytes: &[u8],
        kind: Option<&'static str>,
    ) -> Result<DocumentRow, String> {
        self.require_edit()?;
        let name = name.trim();
        if name.is_empty() {
            return Err("Give the document a name.".into());
        }
        if bytes.is_empty() {
            return Err("That file is empty.".into());
        }
        if bytes.len() > MAX_BYTES {
            return Err("That file is over 25 MB.".into());
        }
        let r = self.read(bytes)?;
        self.store_document(name, bytes, kind.unwrap_or(r.kind), &r)
    }

    /// Store a file whose reading is already done (so a scan is read by OCR only once).
    pub(crate) fn store_document(
        &self,
        name: &str,
        bytes: &[u8],
        kind: &str,
        r: &Reading,
    ) -> Result<DocumentRow, String> {
        let added = (self.clock)().format("%Y-%m-%d").to_string();
        self.db
            .add_document(&NewDoc {
                name,
                kind,
                year: r.year,
                added: &added,
                fields: &r.fields,
                body: &r.body,
                content: bytes,
            })
            .map(view)
            .map_err(|e| e.to_string())
    }

    /// Read a file's text (with OCR for scans and photos) and what kind of document it is.
    pub(crate) fn read(&self, bytes: &[u8]) -> Result<Reading, String> {
        let body = text_of(bytes, self.ocr.as_deref());
        let found = recognise(&body);
        let fields: Vec<DocField> = found
            .fields
            .iter()
            .map(|f| DocField {
                label: f.label.to_string(),
                cents: f.amount.cents(),
            })
            .collect();
        Ok(Reading {
            kind: found.kind.label(),
            year: found.year,
            fields: serde_json::to_string(&fields).map_err(|e| e.to_string())?,
            body,
        })
    }

    /// Read every document with no text again, for files added before text recognition could
    /// read them (or on a computer without it). Returns how many now have text.
    pub fn vault_read_again(&self) -> Result<usize, String> {
        self.require_edit()?;
        let mut now_read = 0;
        for d in self
            .db
            .list_documents("")
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|d| !d.has_text)
        {
            let Some((_, bytes)) = self.db.get_document(d.id).map_err(|e| e.to_string())? else {
                continue;
            };
            let r = self.read(&bytes)?;
            if r.body.trim().is_empty() {
                continue;
            }
            self.db
                .update_document_reading(d.id, r.kind, r.year, &r.fields, &r.body)
                .map_err(|e| e.to_string())?;
            now_read += 1;
        }
        Ok(now_read)
    }

    /// Documents, newest first. `query` matches names, kinds and the text inside.
    pub fn vault_list(&self, query: &str) -> Result<Vec<DocumentRow>, String> {
        Ok(self
            .db
            .list_documents(query)
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(view)
            .collect())
    }

    /// The stored file's name and bytes.
    pub fn vault_get(&self, id: i64) -> Result<(String, Vec<u8>), String> {
        self.db
            .get_document(id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "That document isn't in the vault.".to_string())
    }

    pub fn vault_delete(&self, id: i64) -> Result<(), String> {
        self.require_edit()?;
        if self.db.delete_document(id).map_err(|e| e.to_string())? {
            Ok(())
        } else {
            Err("That document isn't in the vault.".into())
        }
    }
}
