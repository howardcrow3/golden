//! One change to one field of one row.
use crate::clock::Hlc;
use serde::{Deserialize, Serialize};

/// The operation format. An app that meets a newer one stops applying and asks to be updated.
pub const SCHEMA: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OpKind {
    /// Set `field` of the row to `value` (creating the row if needed).
    Set,
    /// Delete the row. `field` and `value` are unused.
    Delete,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Op {
    pub schema: u32,
    /// "account", "txn", "split", "document" or "setting".
    pub table: String,
    /// The row's household-wide id (for settings, the setting key or key/entry).
    pub gid: String,
    pub kind: OpKind,
    #[serde(default)]
    pub field: String,
    #[serde(default)]
    pub value: serde_json::Value,
    pub at: Hlc,
    /// For a set: the clock of the value the editor saw and replaced. A newer edit that
    /// replaces a value its maker never saw is a conflict; one made after seeing it is not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<Hlc>,
}

impl Op {
    pub fn set(table: &str, gid: &str, field: &str, value: serde_json::Value, at: Hlc) -> Op {
        Op {
            schema: SCHEMA,
            table: table.into(),
            gid: gid.into(),
            kind: OpKind::Set,
            field: field.into(),
            value,
            at,
            base: None,
        }
    }

    /// The same edit, made after seeing the value stamped `base`.
    pub fn after(mut self, base: Option<Hlc>) -> Op {
        self.base = base;
        self
    }

    pub fn delete(table: &str, gid: &str, at: Hlc) -> Op {
        Op {
            schema: SCHEMA,
            table: table.into(),
            gid: gid.into(),
            kind: OpKind::Delete,
            field: String::new(),
            value: serde_json::Value::Null,
            at,
            base: None,
        }
    }
}
