//! Every keychain read in the desktop shell goes through here. On macOS an item stays tied to
//! the build that first saved it, so an item saved by an early unsigned or differently signed
//! build makes each new version ask for the login keychain password. After a read succeeds,
//! the window app re-saves the item once per version (`fin_app::keystore::reown`), so it then
//! belongs to the signed app and later signed updates read it without asking.
use fin_app::keystore::{read_recovering, reown, NamedSecrets, ReownLog};
use std::sync::OnceLock;

/// The file that records what this version has re-saved. Set only by the window app, so the
/// `--mcp` process (which can run beside it) only reads and never re-saves.
static LOG: OnceLock<std::path::PathBuf> = OnceLock::new();

pub fn enable_resaving(app_data_dir: &std::path::Path) {
    let _ = LOG.set(app_data_dir.join("keychain-resaved"));
}

fn this_version() -> String {
    format!(
        "{}+{}",
        option_env!("GOLDEN_VERSION").unwrap_or(env!("CARGO_PKG_VERSION")),
        option_env!("GOLDEN_BUILD").unwrap_or("dev")
    )
}

/// One keychain service (`app.golden.desktop`, `studio.turtlebox.golden`).
pub struct Service(pub &'static str);

impl NamedSecrets for Service {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        let entry = keyring::Entry::new(self.0, account).map_err(|e| e.to_string())?;
        match entry.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
    fn set(&self, account: &str, value: &str) -> Result<(), String> {
        keyring::Entry::new(self.0, account)
            .and_then(|e| e.set_password(value))
            .map_err(|e| e.to_string())
    }
    fn delete(&self, account: &str) -> Result<(), String> {
        let entry = keyring::Entry::new(self.0, account).map_err(|e| e.to_string())?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

impl Service {
    /// Read an item (recovering an interrupted re-save), then on macOS re-save it once per
    /// version. A failed re-save is only logged: the value read is still returned.
    pub fn read(&self, account: &str) -> Result<Option<String>, String> {
        let value = read_recovering(self, account)?;
        if let (Some(v), Some(path)) = (&value, LOG.get()) {
            if cfg!(target_os = "macos") {
                let log = ReownLog::new(path, &this_version());
                let item = format!("{}/{}", self.0, account);
                if !log.done(&item) {
                    match reown(self, account, v) {
                        Ok(()) => {
                            if let Err(e) = log.mark(&item) {
                                log::warn!("could not note the keychain re-save: {e}");
                            }
                        }
                        Err(e) => log::warn!("could not re-save keychain item {item}: {e}"),
                    }
                }
            }
        }
        Ok(value)
    }
}
