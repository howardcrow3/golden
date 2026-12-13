//! Per-line history (PLAT-09): what triggers on `txn` recorded, plus split changes the app logs.
use crate::{Db, Result};
use rusqlite::{params, OptionalExtension};

/// One change to a line. `before`/`after` are stored values: for a category, its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRow {
    pub id: i64,
    pub txn_id: i64,
    pub at: String,
    pub field: String,
    pub before: Option<String>,
    pub after: Option<String>,
    pub who: String,
}

impl Db {
    /// Who the following changes are by ("rule", "ask", "assistant", "bank", "statement",
    /// "restore"); `None` goes back to the person.
    pub fn set_history_actor(&self, who: Option<&str>) -> Result<()> {
        match who {
            Some(w) => self.conn.execute(
                "INSERT INTO history_actor(k, who) VALUES (1, ?1) ON CONFLICT(k) DO UPDATE SET who = excluded.who",
                [w],
            )?,
            None => self.conn.execute("DELETE FROM history_actor", [])?,
        };
        Ok(())
    }

    pub fn history_actor(&self) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT who FROM history_actor WHERE k = 1", [], |r| {
                r.get(0)
            })
            .optional()?)
    }

    /// Log a change the triggers can't see (split parts).
    pub fn add_history(
        &self,
        txn_id: i64,
        field: &str,
        before: Option<&str>,
        after: Option<&str>,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO txn_history(txn_id, at, field, before, after, who)
             VALUES (?1, datetime('now','localtime'), ?2, ?3, ?4, coalesce((SELECT who FROM history_actor WHERE k = 1), 'you'))",
            params![txn_id, field, before, after],
        )?;
        Ok(())
    }

    /// A line's history, newest first.
    pub fn txn_history(&self, txn_id: i64) -> Result<Vec<HistoryRow>> {
        let mut st = self.conn.prepare(
            "SELECT id, txn_id, at, field, before, after, who FROM txn_history WHERE txn_id = ?1 ORDER BY id DESC",
        )?;
        let rows = st.query_map([txn_id], |r| {
            Ok(HistoryRow {
                id: r.get(0)?,
                txn_id: r.get(1)?,
                at: r.get(2)?,
                field: r.get(3)?,
                before: r.get(4)?,
                after: r.get(5)?,
                who: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn history_entry(&self, id: i64) -> Result<Option<HistoryRow>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, txn_id, at, field, before, after, who FROM txn_history WHERE id = ?1",
                [id],
                |r| {
                    Ok(HistoryRow {
                        id: r.get(0)?,
                        txn_id: r.get(1)?,
                        at: r.get(2)?,
                        field: r.get(3)?,
                        before: r.get(4)?,
                        after: r.get(5)?,
                        who: r.get(6)?,
                    })
                },
            )
            .optional()?)
    }

    /// The stored value of one history-tracked column of a line, as text.
    pub fn txn_field_raw(&self, txn_id: i64, field: &str) -> Result<Option<String>> {
        let col = match field {
            "category" => "category_id",
            "hidden" | "note" | "tags" | "merchant" | "side" | "owner" => field,
            _ => return Ok(None),
        };
        Ok(self
            .conn
            .query_row(
                &format!("SELECT CAST({col} AS TEXT) FROM txn WHERE id = ?1"),
                [txn_id],
                |r| r.get(0),
            )
            .optional()?
            .flatten())
    }

    /// Set one history-tracked column back to a stored value (the triggers log the undo).
    pub fn set_txn_field_raw(&self, txn_id: i64, field: &str, value: Option<&str>) -> Result<()> {
        let col = match field {
            "category" => "category_id",
            "hidden" | "note" | "tags" | "merchant" | "side" | "owner" => field,
            _ => {
                return Err(crate::DbError::Invalid(
                    "That change can't be undone here.".into(),
                ))
            }
        };
        let v: rusqlite::types::Value = match (field, value) {
            (_, None) => rusqlite::types::Value::Null,
            ("category" | "hidden", Some(s)) => s
                .parse::<i64>()
                .map(rusqlite::types::Value::Integer)
                .unwrap_or(rusqlite::types::Value::Null),
            (_, Some(s)) => rusqlite::types::Value::Text(s.to_string()),
        };
        self.conn.execute(
            &format!("UPDATE txn SET {col} = ?1 WHERE id = ?2"),
            params![v, txn_id],
        )?;
        Ok(())
    }

    pub fn category_name(&self, id: i64) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT name FROM category WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?)
    }

    /// History of lines that no longer exist and aren't in Recently deleted.
    pub fn purge_orphan_history(&self) -> Result<usize> {
        Ok(self.conn.execute(
            "DELETE FROM txn_history WHERE txn_id NOT IN (SELECT id FROM txn) AND txn_id NOT IN (SELECT id FROM txn_trash)",
            [],
        )?)
    }
}

impl Db {
    /// A line's split parts as (category, cents), in order.
    pub fn splits_of(&self, txn_id: i64) -> Result<Vec<(String, i64)>> {
        let mut st = self.conn.prepare(
            "SELECT c.name, s.cents FROM split s JOIN category c ON c.id = s.category_id WHERE s.txn_id = ?1 ORDER BY s.id",
        )?;
        let rows = st.query_map([txn_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }
}
