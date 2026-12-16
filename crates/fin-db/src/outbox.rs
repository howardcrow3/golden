//! Reading the couples-sync outbox: the changes noted by the capture triggers, with each
//! field's current value read in the form a partner's copy can use (names and gids, never this
//! computer's local ids).
use crate::{Db, DbError, Result};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Map, Value};

/// One noted change. `field` is "*" for a new row (all its fields), or one field.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub seq: i64,
    pub table: String,
    pub gid: String,
    pub delete: bool,
    /// Field name to current value. Empty for a delete.
    pub values: Map<String, Value>,
    /// When the change was made, in milliseconds since the Unix epoch.
    pub ms: i64,
}

/// Fields each synced table sends, by sync name.
pub const ACCOUNT_FIELDS: [&str; 10] = [
    "name",
    "kind",
    "institution",
    "last4",
    "closed",
    "opening_cents",
    "amounts_reversed",
    "side",
    "owner",
    "visibility",
];
pub const TXN_FIELDS: [&str; 18] = [
    "account",
    "day",
    "cents",
    "payee",
    "memo",
    "category",
    "stream",
    "pending",
    "note",
    "tags",
    "side",
    "owner",
    "side_by",
    "merchant",
    "hidden",
    "private",
    "external_id",
    "splits",
];
pub const DOCUMENT_FIELDS: [&str; 6] = ["name", "kind", "year", "added", "fields", "txn"];

fn col(v: rusqlite::types::ValueRef<'_>) -> Value {
    use rusqlite::types::ValueRef::*;
    match v {
        Null => Value::Null,
        Integer(i) => json!(i),
        Real(f) => json!(f),
        Text(t) => json!(String::from_utf8_lossy(t)),
        Blob(_) => Value::Null,
    }
}

impl Db {
    pub fn sync_enabled(&self) -> Result<bool> {
        Ok(self
            .conn
            .query_row("SELECT on_ FROM sync_state WHERE k = 1", [], |r| {
                r.get::<_, i64>(0)
            })?
            == 1)
    }

    /// Start or stop noting changes. Turning it on doesn't note what is already there; the
    /// first snapshot carries that.
    pub fn set_sync_enabled(&self, on: bool) -> Result<()> {
        self.conn
            .execute("UPDATE sync_state SET on_ = ?1 WHERE k = 1", [on as i64])?;
        Ok(())
    }

    /// While a partner's changes are applied, they must not be noted as this computer's own.
    pub fn set_sync_applying(&self, applying: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE sync_state SET applying = ?1 WHERE k = 1",
            [applying as i64],
        )?;
        Ok(())
    }

    /// The current values of a synced row's fields, by local id. None when the row is gone.
    pub fn sync_values(
        &self,
        table: &str,
        id: i64,
        fields: &[&str],
    ) -> Result<Option<Map<String, Value>>> {
        let mut out = Map::new();
        let gid: Option<String> = match table {
            "account" | "txn" | "document" => self
                .conn
                .query_row(
                    &format!("SELECT gid FROM {table} WHERE id = ?1"),
                    [id],
                    |r| r.get(0),
                )
                .optional()?
                .flatten(),
            _ => return Err(DbError::Invalid(format!("{table} is not synced"))),
        };
        if gid.is_none() {
            return Ok(None);
        }
        for f in fields {
            let v = match (table, *f) {
                ("txn", "account") => self.conn.query_row(
                    "SELECT a.gid FROM txn t JOIN account a ON a.id = t.account_id WHERE t.id = ?1",
                    [id],
                    |r| Ok(col(r.get_ref(0)?)),
                )?,
                ("txn", "category") => self.conn.query_row(
                    "SELECT c.name FROM txn t LEFT JOIN category c ON c.id = t.category_id WHERE t.id = ?1",
                    [id],
                    |r| Ok(col(r.get_ref(0)?)),
                )?,
                ("txn", "splits") => {
                    let mut st = self.conn.prepare(
                        "SELECT c.name, s.cents, s.side, s.owner FROM split s
                         JOIN category c ON c.id = s.category_id WHERE s.txn_id = ?1 ORDER BY s.id",
                    )?;
                    let parts = st.query_map([id], |r| {
                        Ok(json!({
                            "category": col(r.get_ref(0)?),
                            "cents": col(r.get_ref(1)?),
                            "side": col(r.get_ref(2)?),
                            "owner": col(r.get_ref(3)?),
                        }))
                    })?;
                    Value::Array(parts.collect::<std::result::Result<_, _>>()?)
                }
                ("document", "txn") => self
                    .conn
                    .query_row(
                        "SELECT t.gid FROM receipt_link l JOIN txn t ON t.id = l.txn_id WHERE l.document_id = ?1",
                        [id],
                        |r| Ok(col(r.get_ref(0)?)),
                    )
                    .optional()?
                    .unwrap_or(Value::Null),
                (_, field) => {
                    let known = match table {
                        "account" => ACCOUNT_FIELDS.contains(&field),
                        "txn" => TXN_FIELDS.contains(&field),
                        _ => DOCUMENT_FIELDS.contains(&field),
                    };
                    if !known {
                        return Err(DbError::Invalid(format!("{table}.{field} is not synced")));
                    }
                    self.conn.query_row(
                        &format!("SELECT {field} FROM {table} WHERE id = ?1"),
                        [id],
                        |r| Ok(col(r.get_ref(0)?)),
                    )?
                }
            };
            out.insert(f.to_string(), v);
        }
        Ok(Some(out))
    }

    /// Every change noted since the start, oldest first, with current values: one change per
    /// row holding each field noted (several notes of a field give its latest value), and
    /// changes to rows deleted since are dropped in favour of the delete.
    pub fn sync_changes(&self) -> Result<Vec<Change>> {
        let mut st = self
            .conn
            .prepare("SELECT seq, tbl, rid, gid, field, del, ms FROM sync_outbox ORDER BY seq")?;
        type RowT = (i64, String, Option<i64>, Option<String>, String, bool, i64);
        let noted: Vec<RowT> = st
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get::<_, i64>(5)? == 1,
                    r.get(6)?,
                ))
            })?
            .collect::<std::result::Result<_, _>>()?;
        let mut out: Vec<Change> = vec![];
        // The latest note of each (table, row, field) wins; a delete ends the row's notes.
        let mut seen = std::collections::HashSet::new();
        for (seq, tbl, rid, gid, field, del, ms) in noted.into_iter().rev() {
            if del {
                let Some(g) = gid else { continue };
                if seen.insert((tbl.clone(), g.clone(), "#del".to_string())) {
                    out.push(Change {
                        seq,
                        table: tbl,
                        gid: g,
                        delete: true,
                        values: Map::new(),
                        ms,
                    });
                }
                continue;
            }
            let Some(rid) = rid else { continue };
            let fields: Vec<&str> = match (tbl.as_str(), field.as_str()) {
                ("account", "*") => ACCOUNT_FIELDS.to_vec(),
                ("txn", "*") => TXN_FIELDS.to_vec(),
                ("document", "*") => DOCUMENT_FIELDS.to_vec(),
                (_, f) => vec![f],
            };
            let Some(values) = self.sync_values(&tbl, rid, &fields)? else {
                continue;
            };
            let g: String = self.conn.query_row(
                &format!("SELECT gid FROM {tbl} WHERE id = ?1"),
                [rid],
                |r| r.get(0),
            )?;
            if seen.contains(&(tbl.clone(), g.clone(), "#del".to_string())) {
                continue;
            }
            let fresh: Map<String, Value> = values
                .into_iter()
                .filter(|(k, _)| seen.insert((tbl.clone(), g.clone(), k.clone())))
                .collect();
            if fresh.is_empty() {
                continue;
            }
            // One change per row: older notes of the same row join the newest one.
            match out
                .iter_mut()
                .find(|c| !c.delete && c.table == tbl && c.gid == g)
            {
                Some(c) => c.values.extend(fresh),
                None => out.push(Change {
                    seq,
                    table: tbl,
                    gid: g,
                    delete: false,
                    values: fresh,
                    ms,
                }),
            }
        }
        out.reverse();
        Ok(out)
    }

    /// The setting keys noted as changed, and the newest note number of any kind (0 when none).
    pub fn sync_changed_settings(&self) -> Result<(Vec<String>, i64)> {
        let mut st = self
            .conn
            .prepare("SELECT DISTINCT gid FROM sync_outbox WHERE tbl = 'setting' AND gid IS NOT NULL ORDER BY gid")?;
        let keys = st
            .query_map([], |r| r.get(0))?
            .collect::<std::result::Result<Vec<String>, _>>()?;
        let max: i64 =
            self.conn
                .query_row("SELECT coalesce(max(seq), 0) FROM sync_outbox", [], |r| {
                    r.get(0)
                })?;
        Ok((keys, max))
    }

    /// Choose which setting keys are shared with a partner (and noted when they change).
    pub fn set_sync_setting_keys(&self, keys: &[&str]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM sync_setting_key", [])?;
        for k in keys {
            tx.execute(
                "INSERT OR IGNORE INTO sync_setting_key(key) VALUES (?1)",
                [k],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Forget notes up to and including `seq`, once they are safely written out.
    pub fn clear_sync_changes(&self, upto: i64) -> Result<usize> {
        Ok(self
            .conn
            .execute("DELETE FROM sync_outbox WHERE seq <= ?1", params![upto])?)
    }
}
