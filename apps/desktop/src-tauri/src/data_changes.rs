//! Tells the window when Golden changed data on its own (household sync with a partner, the
//! Inbox and watched folders, receipts, the daily bank refresh, scheduled backups), so the open
//! screens refresh at once. Changes the window asks for itself are announced by the window
//! (dataChanges.svelte.ts), so commands don't emit this.

use serde::Serialize;
use tauri::{AppHandle, Emitter};

/// The window listens for this event name; keep it in step with main.ts.
pub const EVENT: &str = "golden:data-changed";

/// Every data domain the window knows (dataChanges.svelte.ts DOMAINS).
pub const ALL: &[&str] = &[
    "household",
    "plans",
    "accounts",
    "transactions",
    "categories",
    "budgets",
    "goals",
    "documents",
    "tax",
    "settings",
    "license",
];
/// What filing a statement or bill can change.
pub const BOOKS: &[&str] = &[
    "transactions",
    "accounts",
    "documents",
    "categories",
    "budgets",
];

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Changed {
    pub domains: Vec<String>,
}

pub fn payload(domains: &[&str]) -> Changed {
    Changed {
        domains: domains.iter().map(|d| d.to_string()).collect(),
    }
}

/// Tell the window these domains changed. Nothing happens if the window is gone.
pub fn emit(app: &AppHandle, domains: &[&str]) {
    if domains.is_empty() {
        return;
    }
    let _ = app.emit(EVENT, payload(domains));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_lists_the_domains_in_order() {
        assert_eq!(
            payload(BOOKS).domains,
            vec![
                "transactions",
                "accounts",
                "documents",
                "categories",
                "budgets"
            ]
        );
        assert_eq!(
            serde_json::to_string(&payload(&["household"])).unwrap(),
            r#"{"domains":["household"]}"#
        );
    }
}
