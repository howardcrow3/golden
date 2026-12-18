//! Transactions entered by hand (a cash purchase, a payment the bank hasn't shown yet). When the
//! same transaction later arrives from a statement, a scan or a bank link, the two become one:
//! the bank's copy takes over the hand-entered row (its date, payee and keys), and the category
//! and note the person gave are kept. So a payment is never counted twice, whichever came first.
use crate::ledger::{AccountId, NewTxn};
use crate::{Db, Result};
use chrono::{Duration, NaiveDate};
use fin_core::{Grain, PeriodKey};
use rusqlite::{params, OptionalExtension, Transaction};
use std::sync::atomic::{AtomicU64, Ordering};

/// How many days apart a hand-entered row and the bank's copy can be dated (entered on the
/// day it was paid, posted a few days later).
pub const MANUAL_DAYS: i64 = 5;
/// The start of every hand-entered row's dedupe key.
pub const MANUAL_PREFIX: &str = "manual|";

static SEQ: AtomicU64 = AtomicU64::new(0);

fn manual_key() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!(
        "{MANUAL_PREFIX}{nanos}|{}",
        SEQ.fetch_add(1, Ordering::Relaxed)
    )
}

pub(crate) fn period_keys(day: NaiveDate) -> [String; 4] {
    [Grain::Week, Grain::Month, Grain::Quarter, Grain::Year]
        .map(|g| PeriodKey::containing(g, day).to_string())
}

/// The hand-entered row in `account` for `cents` nearest `day`, within [`MANUAL_DAYS`].
pub(crate) fn find_manual(
    tx: &Transaction,
    account: AccountId,
    cents: i64,
    day: NaiveDate,
) -> Result<Option<i64>> {
    Ok(tx
        .query_row(
            "SELECT id FROM txn
             WHERE account_id = ?1 AND cents = ?2 AND dedupe_key LIKE 'manual|%'
               AND day BETWEEN ?3 AND ?4
             ORDER BY abs(julianday(day) - julianday(?5)), id LIMIT 1",
            params![
                account.0,
                cents,
                day - Duration::days(MANUAL_DAYS),
                day + Duration::days(MANUAL_DAYS),
                day
            ],
            |r| r.get(0),
        )
        .optional()?)
}

/// Let the bank's copy take over a hand-entered row: its date, payee and key; the category and
/// note the person gave stay (the bank's memo fills an empty note).
pub(crate) fn take_over(
    tx: &Transaction,
    id: i64,
    day: NaiveDate,
    payee: &str,
    memo: &str,
    dedupe_key: &str,
) -> Result<()> {
    let k = period_keys(day);
    tx.execute(
        "UPDATE txn SET day = ?2, week_key = ?3, month_key = ?4, quarter_key = ?5, year_key = ?6,
            payee = ?7, memo = CASE WHEN memo = '' THEN ?8 ELSE memo END, dedupe_key = ?9
         WHERE id = ?1",
        params![id, day, k[0], k[1], k[2], k[3], payee, memo, dedupe_key],
    )?;
    Ok(())
}

impl Db {
    /// Add a transaction entered by hand. Returns its id.
    pub fn add_manual_txn(&self, t: &NewTxn) -> Result<i64> {
        let cat = match &t.category {
            Some(c) => Some(self.category_id(c)?),
            None => None,
        };
        let k = period_keys(t.day);
        self.conn.execute(
            "INSERT INTO txn(account_id, day, week_key, month_key, quarter_key, year_key, cents, payee, memo, category_id, stream, dedupe_key)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
            params![
                t.account.0,
                t.day,
                k[0],
                k[1],
                k[2],
                k[3],
                t.amount.cents(),
                t.payee,
                t.memo,
                cat,
                t.stream,
                manual_key(),
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// True while a row is still only the hand-entered copy (no bank copy has arrived).
    pub fn is_manual(&self, id: i64) -> Result<bool> {
        Ok(self
            .conn
            .query_row(
                "SELECT dedupe_key LIKE 'manual|%' FROM txn WHERE id = ?1",
                [id],
                |r| r.get::<_, bool>(0),
            )
            .optional()?
            .unwrap_or(false))
    }

    /// Change a row that is still only hand-entered: its account, date, amount and payee.
    /// Returns false (and changes nothing) when the row is gone or a bank copy has taken it over.
    pub fn update_manual_txn(
        &self,
        id: i64,
        account: AccountId,
        day: NaiveDate,
        cents: i64,
        payee: &str,
    ) -> Result<bool> {
        let k = period_keys(day);
        let n = self.conn.execute(
            "UPDATE txn SET account_id = ?2, day = ?3, week_key = ?4, month_key = ?5, quarter_key = ?6,
                year_key = ?7, cents = ?8, payee = ?9
             WHERE id = ?1 AND dedupe_key LIKE 'manual|%'",
            params![id, account.0, day, k[0], k[1], k[2], k[3], cents, payee],
        )?;
        Ok(n == 1)
    }

    /// Ids of rows that are still only hand-entered.
    pub fn manual_ids(&self) -> Result<Vec<i64>> {
        let mut st = self
            .conn
            .prepare("SELECT id FROM txn WHERE dedupe_key LIKE 'manual|%' ORDER BY id")?;
        let ids = st.query_map([], |r| r.get(0))?;
        Ok(ids.collect::<std::result::Result<_, _>>()?)
    }
}
