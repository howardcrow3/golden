//! The merge rules, kept as an in-memory replica of the synced data. The app applies the same
//! decisions to its database; this type is the reference they are tested against.
use crate::clock::Hlc;
use crate::op::{Op, OpKind, SCHEMA};
use serde_json::Value;
use std::collections::BTreeMap;

type RowKey = (String, String);

#[derive(Debug, Clone, Default, PartialEq)]
struct Row {
    fields: BTreeMap<String, (Hlc, Value)>,
    deleted: Option<Hlc>,
}

impl Row {
    /// The newest edit to any field.
    fn newest_edit(&self) -> Option<&Hlc> {
        self.fields.values().map(|(h, _)| h).max()
    }

    fn alive(&self) -> bool {
        match (&self.deleted, self.newest_edit()) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(d), Some(e)) => e > d,
        }
    }
}

/// What applying one operation did.
#[derive(Debug, Clone, PartialEq)]
pub enum Applied {
    /// The operation is the newest for its field (or the delete is the newest); the value now
    /// shown changed from `before` (None when the field or row didn't exist).
    Changed { before: Option<Value> },
    /// Older than what is already there, or already applied: nothing changed.
    Ignored,
    /// A newer edit replaced a different value its maker hadn't seen: both are kept so either
    /// partner can switch back.
    Conflict {
        kept: Value,
        lost: Value,
        lost_at: Hlc,
    },
    /// Made by a newer Golden; not applied.
    TooNew,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Replica {
    rows: BTreeMap<RowKey, Row>,
}

impl Replica {
    pub fn new() -> Replica {
        Replica::default()
    }

    pub fn apply(&mut self, op: &Op) -> Applied {
        if op.schema > SCHEMA {
            return Applied::TooNew;
        }
        let row = self
            .rows
            .entry((op.table.clone(), op.gid.clone()))
            .or_default();
        match op.kind {
            OpKind::Delete => {
                if row.deleted.as_ref().is_some_and(|d| *d >= op.at) {
                    return Applied::Ignored;
                }
                let was_alive = row.alive();
                row.deleted = Some(op.at.clone());
                if was_alive && !row.alive() {
                    Applied::Changed {
                        before: Some(Value::Bool(true)),
                    }
                } else {
                    Applied::Ignored
                }
            }
            OpKind::Set => {
                let was_alive = row.alive();
                match row.fields.get(&op.field) {
                    Some((h, _)) if *h >= op.at => Applied::Ignored,
                    Some((h, v)) => {
                        let (h, v) = (h.clone(), v.clone());
                        row.fields
                            .insert(op.field.clone(), (op.at.clone(), op.value.clone()));
                        if op.base.as_ref() != Some(&h)
                            && h.dev != op.at.dev
                            && v != op.value
                            && was_alive
                        {
                            Applied::Conflict {
                                kept: op.value.clone(),
                                lost: v,
                                lost_at: h,
                            }
                        } else {
                            Applied::Changed { before: Some(v) }
                        }
                    }
                    None => {
                        row.fields
                            .insert(op.field.clone(), (op.at.clone(), op.value.clone()));
                        Applied::Changed { before: None }
                    }
                }
            }
        }
    }

    /// A row's live fields, or None when it doesn't exist or is deleted.
    pub fn row(&self, table: &str, gid: &str) -> Option<BTreeMap<String, Value>> {
        let r = self.rows.get(&(table.to_string(), gid.to_string()))?;
        if !r.alive() || r.fields.is_empty() {
            return None;
        }
        Some(
            r.fields
                .iter()
                .map(|(k, (_, v))| (k.clone(), v.clone()))
                .collect(),
        )
    }

    /// Every live row, sorted: what two replicas compare to prove they agree.
    pub fn live(&self) -> Vec<(String, String, BTreeMap<String, Value>)> {
        self.rows
            .keys()
            .filter_map(|(t, g)| self.row(t, g).map(|f| (t.clone(), g.clone(), f)))
            .collect()
    }
}
