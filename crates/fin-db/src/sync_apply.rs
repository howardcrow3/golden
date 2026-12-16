//! Applying a partner's changes to this database, one field at a time, by household-wide id.
//! Callers turn on `set_sync_applying` first so these writes aren't noted as this computer's own.
use crate::ledger::PeriodKeys;
use crate::outbox::{ACCOUNT_FIELDS, DOCUMENT_FIELDS, TXN_FIELDS};
use crate::{Db, DbError, Result};
use rusqlite::{params, OptionalExtension};
use serde_json::{Map, Value};

fn text(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    }
}

fn int(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64(),
        Value::Bool(b) => Some(*b as i64),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

fn sql_value(v: &Value) -> rusqlite::types::Value {
    use rusqlite::types::Value as V;
    match v {
        Value::Null => V::Null,
        Value::Bool(b) => V::Integer(*b as i64),
        Value::Number(n) => n
            .as_i64()
            .map(V::Integer)
            .unwrap_or_else(|| V::Real(n.as_f64().unwrap_or(0.0))),
        Value::String(s) => V::Text(s.clone()),
        other => V::Text(other.to_string()),
    }
}

/// A field's newest (table, gid, field, clock, value).
pub type FieldRow = (String, String, String, String, Value);
/// A tombstone (table, gid, clock).
pub type TombRow = (String, String, String);
/// An unsettled conflict: (id, table, gid, field, kept, lost).
pub type ConflictRow = (i64, String, String, String, Value, Value);

impl Db {
    /// The clock (as stored JSON) of the newest change applied to a field, if any.
    pub fn sync_field_at(&self, table: &str, gid: &str, field: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT at FROM sync_field WHERE tbl = ?1 AND gid = ?2 AND field = ?3",
                params![table, gid, field],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Note the newest change to a field: its clock and value.
    pub fn set_sync_field(
        &self,
        table: &str,
        gid: &str,
        field: &str,
        at: &str,
        value: &Value,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO sync_field(tbl, gid, field, at, value) VALUES (?1,?2,?3,?4,?5)
             ON CONFLICT(tbl, gid, field) DO UPDATE SET at = excluded.at, value = excluded.value",
            params![table, gid, field, at, value.to_string()],
        )?;
        Ok(())
    }

    /// The newest known value of every field of a row, as the partners agree on it.
    pub fn sync_field_values(&self, table: &str, gid: &str) -> Result<Map<String, Value>> {
        let mut st = self
            .conn
            .prepare("SELECT field, value FROM sync_field WHERE tbl = ?1 AND gid = ?2")?;
        let rows = st.query_map(params![table, gid], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        let mut m = Map::new();
        for row in rows {
            let (f, v) = row?;
            m.insert(f, serde_json::from_str(&v).unwrap_or(Value::Null));
        }
        Ok(m)
    }

    /// Every field clock of a row.
    pub fn sync_row_ats(&self, table: &str, gid: &str) -> Result<Vec<(String, String)>> {
        let mut st = self
            .conn
            .prepare("SELECT field, at FROM sync_field WHERE tbl = ?1 AND gid = ?2")?;
        let rows = st.query_map(params![table, gid], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn sync_tomb(&self, table: &str, gid: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT at FROM sync_tomb WHERE tbl = ?1 AND gid = ?2",
                params![table, gid],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn set_sync_tomb(&self, table: &str, gid: &str, at: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO sync_tomb(tbl, gid, at) VALUES (?1,?2,?3)
             ON CONFLICT(tbl, gid) DO UPDATE SET at = excluded.at",
            params![table, gid, at],
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_sync_conflict(
        &self,
        table: &str,
        gid: &str,
        field: &str,
        kept: &Value,
        lost: &Value,
        lost_at: &str,
        at: &str,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO sync_conflict(tbl, gid, field, kept, lost, lost_at, at) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![table, gid, field, kept.to_string(), lost.to_string(), lost_at, at],
        )?;
        Ok(())
    }

    /// Unsettled conflicts: (id, table, gid, field, kept, lost).
    pub fn sync_conflicts(&self) -> Result<Vec<ConflictRow>> {
        let mut st = self.conn.prepare(
            "SELECT id, tbl, gid, field, kept, lost FROM sync_conflict WHERE settled = 0 ORDER BY id",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or(Value::Null),
                serde_json::from_str(&r.get::<_, String>(5)?).unwrap_or(Value::Null),
            ))
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn settle_sync_conflict(&self, id: i64) -> Result<()> {
        self.conn
            .execute("UPDATE sync_conflict SET settled = 1 WHERE id = ?1", [id])?;
        Ok(())
    }

    /// The value a field shows now, in sync form; None when the row doesn't exist.
    pub fn sync_current(&self, table: &str, gid: &str, field: &str) -> Result<Option<Value>> {
        let Some(id) = self.id_of_gid(table, gid)? else {
            return Ok(None);
        };
        Ok(self
            .sync_values(table, id, &[field])?
            .and_then(|m| m.get(field).cloned()))
    }

    /// Make a row a partner created, from its first fields. Returns its local id, or None when
    /// the fields needed to make it (an account and a day and amount for a line) aren't known.
    pub fn sync_create(
        &self,
        table: &str,
        gid: &str,
        f: &Map<String, Value>,
    ) -> Result<Option<i64>> {
        let made = self.sync_create_row(table, gid, f)?;
        if made.is_some() {
            self.conn.execute(
                "INSERT OR IGNORE INTO sync_origin(tbl, gid) VALUES (?1, ?2)",
                params![table, gid],
            )?;
        }
        Ok(made)
    }

    /// Whether a row was made from a partner's changes (rather than on this computer).
    pub fn sync_from_partner(&self, table: &str, gid: &str) -> Result<bool> {
        Ok(self
            .conn
            .query_row(
                "SELECT 1 FROM sync_origin WHERE tbl = ?1 AND gid = ?2",
                params![table, gid],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }

    /// Forget what the household was told about a row (when it is taken back): its tombstone
    /// stays, so the partner's copy keeps it removed.
    pub fn forget_sync_fields(&self, table: &str, gid: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM sync_field WHERE tbl = ?1 AND gid = ?2",
            params![table, gid],
        )?;
        Ok(())
    }

    /// A line's local id, account id and private flag, by its household id.
    pub fn sync_txn_place(&self, gid: &str) -> Result<Option<(i64, i64, bool)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, account_id, private FROM txn WHERE gid = ?1",
                [gid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? == 1)),
            )
            .optional()?)
    }

    /// Every line of an account: (local id, household id).
    pub fn sync_account_txns(&self, account_id: i64) -> Result<Vec<(i64, String)>> {
        let mut st = self.conn.prepare(
            "SELECT id, gid FROM txn WHERE account_id = ?1 AND gid IS NOT NULL ORDER BY id",
        )?;
        let rows = st.query_map([account_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Receipts attached to an account's lines: (local id, household id).
    pub fn sync_account_documents(&self, account_id: i64) -> Result<Vec<(i64, String)>> {
        let mut st = self.conn.prepare(
            "SELECT d.id, d.gid FROM document d JOIN receipt_link l ON l.document_id = d.id
             JOIN txn t ON t.id = l.txn_id WHERE t.account_id = ?1 AND d.gid IS NOT NULL ORDER BY d.id",
        )?;
        let rows = st.query_map([account_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    fn sync_create_row(
        &self,
        table: &str,
        gid: &str,
        f: &Map<String, Value>,
    ) -> Result<Option<i64>> {
        match table {
            "account" => {
                self.conn.execute(
                    "INSERT INTO account(name, kind, gid) VALUES (?1, ?2, ?3)",
                    params![
                        f.get("name")
                            .and_then(text)
                            .unwrap_or_else(|| "Shared account".into()),
                        f.get("kind")
                            .and_then(text)
                            .unwrap_or_else(|| "other".into()),
                        gid
                    ],
                )?;
                Ok(Some(self.conn.last_insert_rowid()))
            }
            "txn" => {
                let Some(acct_gid) = f.get("account").and_then(text) else {
                    return Ok(None);
                };
                let Some(account) = self.id_of_gid("account", &acct_gid)? else {
                    return Ok(None);
                };
                let (Some(day), Some(cents)) = (
                    f.get("day")
                        .and_then(text)
                        .and_then(|d| d.parse::<chrono::NaiveDate>().ok()),
                    f.get("cents").and_then(int),
                ) else {
                    return Ok(None);
                };
                // This computer's own duplicate key, so importing the same statement here later
                // adds nothing.
                let dedupe = if let Some(rest) = gid.strip_prefix("d:") {
                    rest.find('|').map(|i| format!("{account}{}", &rest[i..]))
                } else {
                    gid.strip_prefix("x:").map(|x| format!("bank|{x}"))
                };
                let k = PeriodKeys::of(day);
                self.conn.execute(
                    "INSERT INTO txn(account_id, day, week_key, month_key, quarter_key, year_key, cents, dedupe_key, gid)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                    params![account, day, k.week, k.month, k.quarter, k.year, cents, dedupe, gid],
                )?;
                Ok(Some(self.conn.last_insert_rowid()))
            }
            "document" => {
                self.conn.execute(
                    "INSERT INTO document(name, kind, added, size, content, gid) VALUES (?1, ?2, ?3, 0, x'', ?4)",
                    params![
                        f.get("name").and_then(text).unwrap_or_else(|| "Document".into()),
                        f.get("kind").and_then(text).unwrap_or_else(|| "Other".into()),
                        f.get("added").and_then(text).unwrap_or_default(),
                        gid
                    ],
                )?;
                Ok(Some(self.conn.last_insert_rowid()))
            }
            other => Err(DbError::Invalid(format!("{other} is not synced"))),
        }
    }

    /// Set one field of a row from a partner's value.
    pub fn sync_set(&self, table: &str, id: i64, field: &str, v: &Value) -> Result<()> {
        match (table, field) {
            ("txn", "account") => {
                let Some(a) = text(v)
                    .map(|g| self.id_of_gid("account", &g))
                    .transpose()?
                    .flatten()
                else {
                    return Ok(());
                };
                self.conn.execute(
                    "UPDATE txn SET account_id = ?1 WHERE id = ?2",
                    params![a, id],
                )?;
            }
            ("txn", "day") => {
                let Some(day) = text(v).and_then(|d| d.parse::<chrono::NaiveDate>().ok()) else {
                    return Ok(());
                };
                let k = PeriodKeys::of(day);
                self.conn.execute(
                    "UPDATE txn SET day=?1, week_key=?2, month_key=?3, quarter_key=?4, year_key=?5 WHERE id=?6",
                    params![day, k.week, k.month, k.quarter, k.year, id],
                )?;
            }
            ("txn", "category") => {
                let cat = match text(v) {
                    Some(name) if !name.trim().is_empty() => Some(self.category_id(name.trim())?),
                    _ => None,
                };
                self.conn.execute(
                    "UPDATE txn SET category_id = ?1 WHERE id = ?2",
                    params![cat, id],
                )?;
            }
            ("txn", "splits") => {
                let tx = self.conn.unchecked_transaction()?;
                tx.execute("DELETE FROM split WHERE txn_id = ?1", [id])?;
                for p in v.as_array().cloned().unwrap_or_default() {
                    let Some(cat) = p.get("category").and_then(text) else {
                        continue;
                    };
                    let cid = self.category_id(cat.trim())?;
                    tx.execute(
                        "INSERT INTO split(txn_id, category_id, cents, side, owner) VALUES (?1,?2,?3,?4,?5)",
                        params![
                            id,
                            cid,
                            p.get("cents").and_then(int).unwrap_or(0),
                            p.get("side").and_then(text),
                            p.get("owner").and_then(text)
                        ],
                    )?;
                }
                tx.commit()?;
            }
            ("document", "txn") => match text(v)
                .map(|g| self.id_of_gid("txn", &g))
                .transpose()?
                .flatten()
            {
                Some(t) => {
                    self.conn.execute(
                        "INSERT OR REPLACE INTO receipt_link(document_id, txn_id) VALUES (?1, ?2)",
                        params![id, t],
                    )?;
                }
                None => {
                    self.conn
                        .execute("DELETE FROM receipt_link WHERE document_id = ?1", [id])?;
                }
            },
            (_, f) => {
                let ok = match table {
                    "account" => ACCOUNT_FIELDS.contains(&f),
                    "txn" => TXN_FIELDS.contains(&f),
                    "document" => DOCUMENT_FIELDS.contains(&f),
                    _ => false,
                };
                if !ok {
                    return Err(DbError::Invalid(format!("{table}.{f} is not synced")));
                }
                self.conn.execute(
                    &format!("UPDATE {table} SET {f} = ?1 WHERE id = ?2"),
                    params![sql_value(v), id],
                )?;
            }
        }
        Ok(())
    }

    /// Remove a row a partner deleted. A line goes to Recently deleted like any other delete.
    pub fn sync_delete(&self, table: &str, id: i64) -> Result<()> {
        match table {
            "account" | "txn" | "document" => {
                self.conn
                    .execute(&format!("DELETE FROM {table} WHERE id = ?1"), [id])?;
                Ok(())
            }
            other => Err(DbError::Invalid(format!("{other} is not synced"))),
        }
    }

    /// Write a setting from a partner's merged value, without noting it as this computer's own
    /// change (callers have turned on applying).
    pub fn sync_put_setting(&self, key: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(v) => self.set_setting(key, v),
            None => self.delete_setting(key),
        }
    }

    /// Rows the partners' changes describe that this computer doesn't have: new rows not made
    /// yet (a line whose account hasn't arrived) and rows that came back after a delete.
    pub fn sync_missing_rows(&self, table: &str) -> Result<Vec<String>> {
        if !matches!(table, "account" | "txn" | "document") {
            return Err(DbError::Invalid(format!("{table} is not synced")));
        }
        let mut st = self.conn.prepare(&format!(
            "SELECT DISTINCT gid FROM sync_field WHERE tbl = ?1
               AND gid NOT IN (SELECT gid FROM {table} WHERE gid IS NOT NULL) ORDER BY gid"
        ))?;
        let rows = st.query_map([table], |r| r.get(0))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Note every existing synced row as new, so turning sync on sends what was there before.
    /// Rows already known to the household (in `sync_field`) are left out.
    pub fn sync_seed_outbox(&self) -> Result<usize> {
        let mut n = 0;
        for t in ["account", "txn", "document"] {
            n += self.conn.execute(
                &format!(
                    "INSERT INTO sync_outbox(tbl, rid, field, ms)
                     SELECT ?1, id, '*', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) FROM {t}
                     WHERE gid NOT IN (SELECT gid FROM sync_field WHERE tbl = ?1)"
                ),
                [t],
            )?;
        }
        n += self.conn.execute(
            "INSERT INTO sync_outbox(tbl, gid, field, ms)
             SELECT 'setting', key, '*', CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) FROM setting
             WHERE key IN (SELECT key FROM sync_setting_key)
               AND key NOT IN (SELECT gid FROM sync_field WHERE tbl = 'setting')",
            [],
        )?;
        Ok(n)
    }

    /// Everything the household knows: every field's newest (table, gid, field, clock, value),
    /// and every tombstone (table, gid, clock).
    pub fn sync_everything(&self) -> Result<(Vec<FieldRow>, Vec<TombRow>)> {
        let mut st = self.conn.prepare(
            "SELECT tbl, gid, field, at, value FROM sync_field ORDER BY tbl, gid, field",
        )?;
        let fields = st
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or(Value::Null),
                ))
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let mut st = self
            .conn
            .prepare("SELECT tbl, gid, at FROM sync_tomb ORDER BY tbl, gid")?;
        let tombs = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok((fields, tombs))
    }

    /// Forget everything about the household: change capture off and every sync table
    /// emptied. The accounts and lines themselves stay.
    pub fn sync_reset(&self) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute_batch(
            "UPDATE sync_state SET on_ = 0, applying = 0 WHERE k = 1;
             DELETE FROM sync_outbox; DELETE FROM sync_field; DELETE FROM sync_tomb;
             DELETE FROM sync_conflict; DELETE FROM sync_cursor; DELETE FROM sync_origin;
             DELETE FROM setting WHERE key LIKE 'sync.%';",
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Lines whose split parts don't add up to the line's amount (should be none).
    pub fn unbalanced_splits(&self) -> Result<Vec<i64>> {
        let mut st = self.conn.prepare(
            "SELECT t.id FROM txn t JOIN split s ON s.txn_id = t.id GROUP BY t.id HAVING sum(s.cents) != t.cents",
        )?;
        let rows = st.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// How far this computer has read a partner device's files.
    pub fn sync_cursor(&self, device: &str) -> Result<i64> {
        Ok(self
            .conn
            .query_row(
                "SELECT seq FROM sync_cursor WHERE device = ?1",
                [device],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0))
    }

    pub fn set_sync_cursor(&self, device: &str, seq: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO sync_cursor(device, seq) VALUES (?1, ?2)
             ON CONFLICT(device) DO UPDATE SET seq = max(seq, excluded.seq)",
            params![device, seq],
        )?;
        Ok(())
    }
}
