//! Where the database key lives. The desktop shell implements `KeyStore` over the OS keychain;
//! tests use `MemoryKeyStore`. The key never touches the database folder.
use std::cell::RefCell;

pub trait KeyStore {
    fn get(&self) -> Result<Option<String>, String>;
    fn set(&self, key: &str) -> Result<(), String>;
}

#[derive(Default)]
pub struct MemoryKeyStore(RefCell<Option<String>>);

impl KeyStore for MemoryKeyStore {
    fn get(&self) -> Result<Option<String>, String> {
        Ok(self.0.borrow().clone())
    }
    fn set(&self, key: &str) -> Result<(), String> {
        *self.0.borrow_mut() = Some(key.to_string());
        Ok(())
    }
}

/// A fresh 256-bit key as hex.
pub fn generate_key() -> Result<String, String> {
    let mut buf = [0u8; 32];
    getrandom::getrandom(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf.iter().map(|b| format!("{b:02x}")).collect())
}

/// The stored key, creating and saving one on first run.
pub fn key_or_create(store: &dyn KeyStore) -> Result<(String, bool), String> {
    if let Some(k) = store.get()? {
        return Ok((k, false));
    }
    let k = generate_key()?;
    store.set(&k)?;
    Ok((k, true))
}

#[cfg(feature = "sqlcipher")]
pub use private::open_private;

#[cfg(feature = "sqlcipher")]
mod private {
    use super::*;
    use fin_db::Db;
    use std::path::Path;

    /// Open the household database encrypted with the keychain key. A database left by an
    /// older unencrypted build is upgraded in place first. If the file exists but the key is
    /// missing (and the file is already encrypted) this fails rather than starting empty.
    pub fn open_private(path: &Path, store: &dyn KeyStore) -> Result<Db, String> {
        let existing = path.exists();
        // Check before creating a key: a fresh key can never open an encrypted file, and saving
        // it would leave a wrong key where the real one belongs.
        if existing && !Db::is_plain_file(path) && store.get()?.is_none() {
            return Err("The encryption key for your data is missing from the system keychain, so the existing database cannot be opened. Restore the key or move the file aside to start fresh.".into());
        }
        let (key, _) = key_or_create(store)?;
        if existing && Db::is_plain_file(path) {
            Db::encrypt_plain_file(path, &key).map_err(|e| e.to_string())?;
        }
        Db::open_encrypted(path, &key).map_err(|e| e.to_string())
    }
}

/// Named secrets in one keychain service (the desktop shell wraps the OS keychain; tests use
/// `MemorySecrets`). Used to re-save items so the running, signed app owns them.
pub trait NamedSecrets {
    fn get(&self, account: &str) -> Result<Option<String>, String>;
    fn set(&self, account: &str, value: &str) -> Result<(), String>;
    fn delete(&self, account: &str) -> Result<(), String>;
}

/// The spare copy kept while an item is re-saved, so the value is never only in memory.
pub fn spare_name(account: &str) -> String {
    format!("{account}.resaving")
}

/// Read an item, falling back to the spare copy a re-save interrupted part way (the copy is put
/// back under the real name). `None` only when neither exists.
pub fn read_recovering(store: &dyn NamedSecrets, account: &str) -> Result<Option<String>, String> {
    if let Some(v) = store.get(account)? {
        return Ok(Some(v));
    }
    let spare = spare_name(account);
    match store.get(&spare)? {
        Some(v) => {
            store.set(account, &v)?;
            if store.get(account)?.as_deref() == Some(v.as_str()) {
                let _ = store.delete(&spare);
            }
            Ok(Some(v))
        }
        None => Ok(None),
    }
}

/// Re-create `account` holding `value` (already read), so the keychain item belongs to the app
/// that runs now. On macOS an item stays tied to the build that first saved it; when that build
/// was signed differently (an early unsigned build) every later version asks for the login
/// password. A new item is owned by this signed app, and later signed updates read it silently.
///
/// Safe at every step: the value is first saved and checked under a spare name, and the spare
/// is removed only after the real item reads back the same. If anything fails part way,
/// `read_recovering` finds the spare next time.
pub fn reown(store: &dyn NamedSecrets, account: &str, value: &str) -> Result<(), String> {
    let spare = spare_name(account);
    store.set(&spare, value)?;
    if store.get(&spare)?.as_deref() != Some(value) {
        let _ = store.delete(&spare);
        return Err("the spare copy did not read back".into());
    }
    store.delete(account)?;
    store.set(account, value)?;
    if store.get(account)?.as_deref() != Some(value) {
        return Err("the re-saved item did not read back; the spare copy is kept".into());
    }
    store.delete(&spare)
}

/// Which items this version has already re-saved: a small file in the app data folder holding
/// the version and one item per line. A new version starts the list again, so an install
/// moved from an unsigned or differently signed build is repaired once, then left alone.
pub struct ReownLog {
    path: std::path::PathBuf,
    version: String,
}

impl ReownLog {
    pub fn new(path: impl Into<std::path::PathBuf>, version: &str) -> Self {
        ReownLog {
            path: path.into(),
            version: version.to_string(),
        }
    }
    fn items(&self) -> Vec<String> {
        let Ok(text) = std::fs::read_to_string(&self.path) else {
            return Vec::new();
        };
        let mut lines = text.lines();
        if lines.next() != Some(self.version.as_str()) {
            return Vec::new();
        }
        lines.map(str::to_string).collect()
    }
    pub fn done(&self, item: &str) -> bool {
        self.items().iter().any(|i| i == item)
    }
    pub fn mark(&self, item: &str) -> Result<(), String> {
        let mut items = self.items();
        if items.iter().any(|i| i == item) {
            return Ok(());
        }
        items.push(item.to_string());
        let mut text = self.version.clone();
        for i in &items {
            text.push('\n');
            text.push_str(i);
        }
        text.push('\n');
        std::fs::write(&self.path, text).map_err(|e| e.to_string())
    }
}

/// In-memory `NamedSecrets` for tests; `fail_set_for` makes one account's saves fail.
#[derive(Default)]
pub struct MemorySecrets {
    pub items: RefCell<std::collections::BTreeMap<String, String>>,
    pub fail_set_for: RefCell<Option<String>>,
}

impl NamedSecrets for MemorySecrets {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        Ok(self.items.borrow().get(account).cloned())
    }
    fn set(&self, account: &str, value: &str) -> Result<(), String> {
        if self.fail_set_for.borrow().as_deref() == Some(account) {
            return Err("keychain refused".into());
        }
        self.items
            .borrow_mut()
            .insert(account.to_string(), value.to_string());
        Ok(())
    }
    fn delete(&self, account: &str) -> Result<(), String> {
        self.items.borrow_mut().remove(account);
        Ok(())
    }
}
