//! Recently deleted lines. Deleting a line moves it, its split parts and its receipt links into
//! `txn_trash` as JSON, so no other query has to know about deleted lines and nothing deleted
//! can be counted. Restoring puts the same rows back under the same id. A trigger keeps a
//! re-import or bank sync from adding a deleted line back while it is in the trash.
use crate::{Db, DbError, Result};
use rusqlite::types::{Value, ValueRef};
use rusqlite::{params, OptionalExtension, Transaction};
use serde_json::{Map, Value as Json};

/// A line in Recently deleted.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashedTxn {
    pub id: i64,
    pub deleted_at: String,
    pub day: String,
    pub payee: String,
    pub cents: i64,
    pub account: String,
}

fn to_json(v: ValueRef<'_>) -> Json {
    match v {
        ValueRef::Null => Json::Null,
        ValueRef::Integer(i) => Json::from(i),
        ValueRef::Real(f) => Json::from(f),
        ValueRef::Text(t) => Json::from(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Blob(b) => Json::from(b.iter().map(|x| format!("{x:02x}")).collect::<String>()),
    }
}

fn from_json(v: &Json) -> Value {
    match v {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Integer(*b as i64),
        Json::Number(n) => n
            .as_i64()
            .map(Value::Integer)
            .unwrap_or_else(|| Value::Real(n.as_f64().unwrap_or(0.0))),
        Json::String(s) => Value::Text(s.clone()),
        other => Value::Text(other.to_string()),
    }
}

/// Every row of `table` where `col = id`, each as a column-name map.
fn rows_json(tx: &Transaction, table: &str, col: &str, id: i64) -> Result<Vec<Json>> {
    let mut stmt = tx.prepare(&format!("SELECT * FROM {table} WHERE {col} = ?1"))?;
    let names: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
    let mut rows = stmt.query([id])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let mut m = Map::new();
        for (i, n) in names.iter().enumerate() {
            m.insert(n.clone(), to_json(r.get_ref(i)?));
        }
        out.push(Json::Object(m));
    }
    Ok(out)
}

/// The columns `table` has now, so a row saved before a later schema change still restores.
fn columns(tx: &Transaction, table: &str) -> Result<Vec<String>> {
    let mut stmt = tx.prepare(&format!("PRAGMA table_info({table})"))?;
    let cols = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(cols)
}

fn insert_row(tx: &Transaction, table: &str, row: &Json) -> Result<()> {
    let Json::Object(m) = row else {
        return Err(DbError::Invalid("a deleted row could not be read".into()));
    };
    let have = columns(tx, table)?;
    let cols: Vec<&String> = m.keys().filter(|k| have.contains(k)).collect();
    let marks = (1..=cols.len())
        .map(|i| format!("?{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let names = cols
        .iter()
        .map(|c| c.as_str())
        .collect::<Vec<_>>()
        .join(",");
    let values: Vec<Value> = cols.iter().map(|c| from_json(&m[c.as_str()])).collect();
    tx.execute(
        &format!("INSERT INTO {table}({names}) VALUES ({marks})"),
        rusqlite::params_from_iter(values),
    )?;
    Ok(())
}

impl Db {
    /// Move lines to Recently deleted. Returns how many were deleted.
    pub fn delete_txns(&self, ids: &[i64], today: &str) -> Result<usize> {
        let tx = self.conn.unchecked_transaction()?;
        let mut n = 0;
        for &id in ids {
            let Some(row) = rows_json(&tx, "txn", "id", id)?.into_iter().next() else {
                continue;
            };
            let splits = rows_json(&tx, "split", "txn_id", id)?;
            let links = rows_json(&tx, "receipt_link", "txn_id", id)?;
            tx.execute(
                "INSERT OR REPLACE INTO txn_trash(id, deleted_at, row_json, splits_json, links_json, dedupe_key, external_id)
                 VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![
                    id,
                    today,
                    row.to_string(),
                    Json::Array(splits).to_string(),
                    Json::Array(links).to_string(),
                    row["dedupe_key"].as_str(),
                    row["external_id"].as_str(),
                ],
            )?;
            tx.execute("DELETE FROM txn WHERE id = ?1", [id])?;
            n += 1;
        }
        tx.commit()?;
        Ok(n)
    }

    /// Recently deleted lines, newest first.
    pub fn trashed_txns(&self) -> Result<Vec<TrashedTxn>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, deleted_at, row_json FROM txn_trash ORDER BY deleted_at DESC, id DESC",
        )?;
        let raw: Vec<(i64, String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<std::result::Result<_, _>>()?;
        let mut out = Vec::with_capacity(raw.len());
        for (id, deleted_at, json) in raw {
            let row: Json = serde_json::from_str(&json).unwrap_or(Json::Null);
            let account_id = row["account_id"].as_i64().unwrap_or(0);
            let account: String = self
                .conn
                .query_row(
                    "SELECT name FROM account WHERE id = ?1",
                    [account_id],
                    |r| r.get(0),
                )
                .optional()?
                .unwrap_or_else(|| "An account that was removed".into());
            out.push(TrashedTxn {
                id,
                deleted_at,
                day: row["day"].as_str().unwrap_or("").into(),
                payee: row["payee"].as_str().unwrap_or("").into(),
                cents: row["cents"].as_i64().unwrap_or(0),
                account,
            });
        }
        Ok(out)
    }

    /// Put a deleted line back, with its split parts and receipt links.
    pub fn restore_txn(&self, id: i64) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        let found: Option<(String, String, String)> = tx
            .query_row(
                "SELECT row_json, splits_json, links_json FROM txn_trash WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((row, splits, links)) = found else {
            return Err(DbError::NotFound(
                "That line is no longer in Recently deleted.".into(),
            ));
        };
        let row: Json = serde_json::from_str(&row).map_err(|e| DbError::Invalid(e.to_string()))?;
        let account_id = row["account_id"].as_i64().unwrap_or(0);
        let account: Option<i64> = tx
            .query_row("SELECT id FROM account WHERE id = ?1", [account_id], |r| {
                r.get(0)
            })
            .optional()?;
        if account.is_none() {
            return Err(DbError::Invalid(
                "Its account was removed, so this line can't be restored.".into(),
            ));
        }
        // Off the trash first, so the trigger that keeps deleted lines out lets this one in.
        tx.execute("DELETE FROM txn_trash WHERE id = ?1", [id])?;
        let taken: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM txn WHERE id = ?1 OR (dedupe_key IS NOT NULL AND dedupe_key = ?2)
                OR (external_id IS NOT NULL AND external_id = ?3))",
            params![id, row["dedupe_key"].as_str(), row["external_id"].as_str()],
            |r| r.get(0),
        )?;
        if taken {
            return Err(DbError::Invalid(
                "This line is already back in your transactions.".into(),
            ));
        }
        insert_row(&tx, "txn", &row)?;
        for s in serde_json::from_str::<Vec<Json>>(&splits).unwrap_or_default() {
            insert_row(&tx, "split", &s)?;
        }
        for l in serde_json::from_str::<Vec<Json>>(&links).unwrap_or_default() {
            // A receipt deleted since then simply isn't linked again.
            let doc = l["document_id"].as_i64().unwrap_or(0);
            let doc_there: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM document WHERE id = ?1)
                    AND NOT EXISTS(SELECT 1 FROM receipt_link WHERE document_id = ?1)",
                [doc],
                |r| r.get(0),
            )?;
            if doc_there {
                insert_row(&tx, "receipt_link", &l)?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Forget lines deleted before `cutoff` (YYYY-MM-DD). Returns how many.
    pub fn purge_trash(&self, cutoff: &str) -> Result<usize> {
        Ok(self
            .conn
            .execute("DELETE FROM txn_trash WHERE deleted_at < ?1", [cutoff])?)
    }
}
