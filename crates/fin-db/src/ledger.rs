use crate::sides::{Side, PART_SIDE, TXN_SIDE};
use crate::{Db, DbError, Result};
use chrono::NaiveDate;
use fin_core::{Grain, Money, PeriodKey};
use rusqlite::{params, OptionalExtension};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountId(pub i64);

/// SQL for "not money moved between the household's own accounts" on the `txn` table.
const NOT_TRANSFER: &str =
    "coalesce((SELECT name FROM category WHERE id = category_id), '') <> 'Transfer' AND netted = 0 AND hidden = 0";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTxn {
    pub account: AccountId,
    pub day: NaiveDate,
    pub amount: Money,
    pub payee: String,
    pub memo: String,
    pub category: Option<String>,
    pub stream: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Txn {
    pub id: i64,
    pub account: AccountId,
    pub day: NaiveDate,
    pub amount: Money,
    pub payee: String,
    pub memo: String,
    pub category: Option<String>,
    pub stream: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeriodTotal {
    pub period: String,
    pub income: Money,
    pub spending: Money,
    pub net: Money,
    pub count: i64,
}

/// What to group category totals by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    Spending,
    Income,
}

/// What makes an imported row the same as one already stored; `#n` is appended per copy.
fn import_key(t: &NewTxn) -> String {
    format!(
        "{}|{}|{}|{}|{}",
        t.account.0,
        t.day,
        t.amount.cents(),
        t.payee,
        t.memo
    )
}

fn grain_col(g: Grain) -> &'static str {
    match g {
        Grain::Week => "week_key",
        Grain::Month => "month_key",
        Grain::Quarter => "quarter_key",
        Grain::Year => "year_key",
    }
}

impl Db {
    pub fn add_account(
        &self,
        name: &str,
        kind: &str,
        institution: Option<&str>,
        last4: Option<&str>,
    ) -> Result<AccountId> {
        self.conn.execute(
            "INSERT INTO account(name, kind, institution, last4) VALUES (?1,?2,?3,?4)",
            params![name, kind, institution, last4],
        )?;
        Ok(AccountId(self.conn.last_insert_rowid()))
    }

    /// Institution (or hand-entered holding label) by account id, where there is one.
    pub fn account_institutions(&self) -> Result<std::collections::HashMap<i64, String>> {
        let mut st = self
            .conn
            .prepare("SELECT id, institution FROM account WHERE institution IS NOT NULL AND institution <> ''")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Find an account by exact name, creating it when missing.
    pub fn find_or_add_account(&self, name: &str, kind: &str) -> Result<AccountId> {
        if let Some(id) = self
            .conn
            .query_row("SELECT id FROM account WHERE name=?1", [name], |r| r.get(0))
            .optional()?
        {
            return Ok(AccountId(id));
        }
        self.add_account(name, kind, None, None)
    }

    /// Each open account's institution and last four digits, where known.
    #[allow(clippy::type_complexity)]
    pub fn account_identities(&self) -> Result<Vec<(AccountId, Option<String>, Option<String>)>> {
        let mut st = self
            .conn
            .prepare("SELECT id, institution, last4 FROM account WHERE closed=0 ORDER BY id")?;
        let rows = st.query_map([], |r| Ok((AccountId(r.get(0)?), r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Rename an account and say which institution it's at (a statement named it wrongly).
    pub fn rename_account_at(&self, id: AccountId, name: &str, institution: &str) -> Result<bool> {
        Ok(self.conn.execute(
            "UPDATE account SET name=?1, institution=?2 WHERE id=?3",
            params![name, institution, id.0],
        )? > 0)
    }

    /// Record which institution an account is at and its last four digits (only fills blanks).
    pub fn fill_account_identity(
        &self,
        id: AccountId,
        institution: Option<&str>,
        last4: Option<&str>,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE account SET institution=coalesce(nullif(institution,''), ?1),
                                last4=coalesce(nullif(last4,''), ?2) WHERE id=?3",
            params![institution, last4, id.0],
        )?;
        Ok(())
    }

    /// The sum of an account's lines up to and including `day` (its opening amount not included).
    pub fn account_sum_through(&self, id: AccountId, day: NaiveDate) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT coalesce(sum(cents),0) FROM txn WHERE account_id=?1 AND day<=?2",
            params![id.0, day.format("%Y-%m-%d").to_string()],
            |r| r.get(0),
        )?)
    }

    /// What an account held before its first imported statement (0 when unset).
    pub fn opening_of(&self, id: AccountId) -> Result<i64> {
        Ok(self
            .conn
            .query_row(
                "SELECT opening_cents FROM account WHERE id=?1",
                [id.0],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0))
    }

    /// The highest transaction id so far (0 with none).
    pub fn max_txn_id(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT coalesce(max(id),0) FROM txn", [], |r| r.get(0))?)
    }

    /// The newest line's day in an account (YYYY-MM-DD), if it has any.
    pub fn last_day_of(&self, account: AccountId) -> Result<Option<String>> {
        Ok(self.conn.query_row(
            "SELECT MAX(day) FROM txn WHERE account_id=?1",
            [account.0],
            |r| r.get(0),
        )?)
    }

    /// An account's transactions added after `after` (an id from [`Db::max_txn_id`]).
    pub fn txn_ids_after(&self, account: AccountId, after: i64) -> Result<Vec<i64>> {
        let mut st = self
            .conn
            .prepare("SELECT id FROM txn WHERE account_id=?1 AND id>?2 ORDER BY id")?;
        let rows = st.query_map(params![account.0, after], |r| r.get(0))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Remove transactions for good (with their splits and links), not to Recently deleted, so
    /// the same lines can come in again later.
    pub fn remove_txns(&self, ids: &[i64]) -> Result<usize> {
        let mut n = 0;
        for id in ids {
            n += self.conn.execute("DELETE FROM txn WHERE id=?1", [id])?;
        }
        Ok(n)
    }

    /// Remove an account and everything recorded in it.
    pub fn delete_account_and_lines(&self, id: AccountId) -> Result<()> {
        self.conn
            .execute("DELETE FROM txn WHERE account_id=?1", [id.0])?;
        self.conn
            .execute("DELETE FROM account WHERE id=?1", [id.0])?;
        Ok(())
    }

    /// Set what an account held before its first imported statement.
    pub fn set_opening(&self, id: AccountId, cents: i64) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE account SET opening_cents=?1 WHERE id=?2",
            params![cents, id.0],
        )?;
        if n == 0 {
            return Err(rusqlite::Error::QueryReturnedNoRows.into());
        }
        Ok(())
    }

    /// Opening balance per open account.
    pub fn openings(&self) -> Result<Vec<(AccountId, i64)>> {
        let mut st = self
            .conn
            .prepare("SELECT id, opening_cents FROM account WHERE closed=0 ORDER BY id")?;
        let rows = st.query_map([], |r| Ok((AccountId(r.get(0)?), r.get::<_, i64>(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Whether the account's CSV files print charges as positive amounts: None to detect it
    /// from each file, Some(true) to always turn them round, Some(false) never.
    pub fn set_amounts_reversed(&self, id: AccountId, reversed: Option<bool>) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE account SET amounts_reversed=?1 WHERE id=?2",
            params![reversed, id.0],
        )?;
        if n == 0 {
            return Err(rusqlite::Error::QueryReturnedNoRows.into());
        }
        Ok(())
    }

    /// The setting `set_amounts_reversed` stores, per open account.
    pub fn amounts_reversed(&self) -> Result<Vec<(AccountId, Option<bool>)>> {
        let mut st = self
            .conn
            .prepare("SELECT id, amounts_reversed FROM account WHERE closed=0 ORDER BY id")?;
        let rows = st.query_map([], |r| Ok((AccountId(r.get(0)?), r.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// The setting for one account (open or closed); None when unset or no such account.
    pub fn account_amounts_reversed(&self, id: AccountId) -> Result<Option<bool>> {
        Ok(self
            .conn
            .query_row(
                "SELECT amounts_reversed FROM account WHERE id=?1",
                [id.0],
                |r| r.get::<_, Option<bool>>(0),
            )
            .optional()?
            .flatten())
    }

    /// All open accounts with their current balance, oldest first.
    pub fn accounts(&self) -> Result<Vec<(AccountId, String, String, Money)>> {
        let mut st = self.conn.prepare(
            "SELECT a.id, a.name, a.kind, a.opening_cents + coalesce(sum(t.cents),0) FROM account a
             LEFT JOIN txn t ON t.account_id=a.id WHERE a.closed=0 GROUP BY a.id ORDER BY a.id",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                AccountId(r.get(0)?),
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                Money::from_cents(r.get(3)?),
            ))
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub(crate) fn category_id(&self, name: &str) -> Result<i64> {
        if let Some(id) = self
            .conn
            .query_row("SELECT id FROM category WHERE name=?1", [name], |r| {
                r.get(0)
            })
            .optional()?
        {
            return Ok(id);
        }
        self.conn.execute(
            "INSERT INTO category(name, kind) VALUES (?1,'expense')",
            [name],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Insert a transaction. Returns `Ok(None)` when an identical one (same account, day,
    /// amount, payee, memo) was already imported, so re-importing a file adds nothing.
    pub fn add_txn(&self, t: &NewTxn) -> Result<Option<i64>> {
        let cat = match &t.category {
            Some(c) => Some(self.category_id(c)?),
            None => None,
        };
        let key = import_key(t);
        let n = self.conn.execute(
            "INSERT OR IGNORE INTO txn(account_id, day, week_key, month_key, quarter_key, year_key, cents, payee, memo, category_id, stream, dedupe_key)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
            params![
                t.account.0,
                t.day,
                PeriodKey::containing(Grain::Week, t.day).to_string(),
                PeriodKey::containing(Grain::Month, t.day).to_string(),
                PeriodKey::containing(Grain::Quarter, t.day).to_string(),
                PeriodKey::containing(Grain::Year, t.day).to_string(),
                t.amount.cents(),
                t.payee,
                t.memo,
                cat,
                t.stream,
                format!("{key}#0"),
            ],
        )?;
        Ok(if n == 0 {
            None
        } else {
            Some(self.conn.last_insert_rowid())
        })
    }

    /// Import a whole file's rows atomically. Identical rows inside the batch get distinct
    /// sequence numbers (two $4 coffees on one day), and re-importing the same batch adds nothing.
    pub fn import_batch(&mut self, rows: &[NewTxn]) -> Result<ImportSummary> {
        let tx = self.conn.transaction()?;
        let mut seen: std::collections::HashMap<String, usize> = Default::default();
        let mut summary = ImportSummary::default();
        // Rows already in the ledger before this file, for spotting the same transaction
        // described differently (another file format, or an overlapping statement).
        let mut existing = Self::existing_for_fuzzy(&tx, rows)?;
        // A row dated a day or two off only counts as a repeat inside a period one earlier
        // import covered (both days in the same file's span); just past a statement's end, or
        // in a month not imported yet, it is that period's own purchase.
        let spans: Vec<(i64, NaiveDate, NaiveDate)> = {
            let mut st = tx.prepare("SELECT account_id, first_day, last_day FROM import_span")?;
            let it = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            it.collect::<std::result::Result<_, rusqlite::Error>>()?
        };
        let covered = |account: i64, a: NaiveDate, b: NaiveDate| {
            spans.iter().any(|(acct, lo, hi)| {
                *acct == account && a >= *lo && a <= *hi && b >= *lo && b <= *hi
            })
        };
        // The dates this file covers, per account. When it covers a stored row's own day but
        // has no copy of it there (same-day copies are settled first), its line a day or two
        // off is that row dated differently, even just past the earlier statement's end.
        let mut incoming: std::collections::HashMap<i64, (NaiveDate, NaiveDate)> =
            Default::default();
        for t in rows {
            let e = incoming.entry(t.account.0).or_insert((t.day, t.day));
            e.0 = e.0.min(t.day);
            e.1 = e.1.max(t.day);
        }
        let file_covers = |account: i64, day: NaiveDate| {
            incoming
                .get(&account)
                .is_some_and(|(lo, hi)| day >= *lo && day <= *hi)
        };
        let dedupes: Vec<String> = rows
            .iter()
            .map(|t| {
                let key = import_key(t);
                let seq = seen.entry(key.clone()).or_insert(0);
                let dedupe = format!("{key}#{seq}");
                *seq += 1;
                dedupe
            })
            .collect();
        // Which incoming rows are already stored. Exact copies are settled first, then
        // same-day near copies, then ones a day or two off (nearest first), so a looser match
        // never takes the stored row that another incoming row is a closer copy of; otherwise
        // a genuinely new purchase listed earlier in the file could be skipped in its place.
        let mut skip = vec![false; rows.len()];
        for (i, dedupe) in dedupes.iter().enumerate() {
            let exact: Option<i64> = tx
                .query_row("SELECT id FROM txn WHERE dedupe_key=?1", [dedupe], |r| {
                    r.get(0)
                })
                .optional()?;
            if let Some(id) = exact {
                existing.retain(|e| e.id != id);
                skip[i] = true;
            }
        }
        // A row entered by hand for the same amount a few days around: this line is it, so it
        // takes that row over (keeping the person's category and note) instead of adding a copy.
        for (i, t) in rows.iter().enumerate() {
            if skip[i] {
                continue;
            }
            if let Some(id) = crate::manual::find_manual(&tx, t.account, t.amount.cents(), t.day)? {
                crate::manual::take_over(&tx, id, t.day, &t.payee, &t.memo, &dedupes[i])?;
                existing.retain(|e| e.id != id);
                skip[i] = true;
            }
        }
        for same_day in [true, false] {
            for (i, t) in rows.iter().enumerate() {
                if skip[i] {
                    continue;
                }
                let near = existing
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| {
                        e.account == t.account.0
                            && e.cents == t.amount.cents()
                            && if same_day {
                                e.day == t.day
                            } else {
                                (e.day - t.day).num_days().abs() <= crate::dupes::NEAR_DAYS
                                    && (covered(e.account, e.day, t.day)
                                        || file_covers(e.account, e.day))
                            }
                            && crate::dupes::same_payee(&e.payee, &t.payee)
                    })
                    .min_by_key(|(_, e)| (e.day - t.day).num_days().abs())
                    .map(|(j, _)| j);
                if let Some(j) = near {
                    existing.remove(j);
                    skip[i] = true;
                }
            }
        }
        for (i, t) in rows.iter().enumerate() {
            if skip[i] {
                summary.skipped += 1;
                continue;
            }
            let dedupe = &dedupes[i];
            let cat: Option<i64> = match &t.category {
                Some(c) => {
                    let existing: Option<i64> = tx
                        .query_row("SELECT id FROM category WHERE name=?1", [c], |r| r.get(0))
                        .optional()?;
                    Some(match existing {
                        Some(id) => id,
                        None => {
                            tx.execute(
                                "INSERT INTO category(name, kind) VALUES (?1,'expense')",
                                [c],
                            )?;
                            tx.last_insert_rowid()
                        }
                    })
                }
                None => None,
            };
            let n = tx.execute(
                "INSERT OR IGNORE INTO txn(account_id, day, week_key, month_key, quarter_key, year_key, cents, payee, memo, category_id, stream, dedupe_key)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
                params![
                    t.account.0,
                    t.day,
                    PeriodKey::containing(Grain::Week, t.day).to_string(),
                    PeriodKey::containing(Grain::Month, t.day).to_string(),
                    PeriodKey::containing(Grain::Quarter, t.day).to_string(),
                    PeriodKey::containing(Grain::Year, t.day).to_string(),
                    t.amount.cents(),
                    t.payee,
                    t.memo,
                    cat,
                    t.stream,
                    dedupe,
                ],
            )?;
            if n == 0 {
                summary.skipped += 1;
            } else {
                summary.added += 1;
            }
        }
        // Remember the dates this file covered, per account.
        let mut file_spans: std::collections::BTreeMap<i64, (NaiveDate, NaiveDate)> =
            Default::default();
        for t in rows {
            let e = file_spans.entry(t.account.0).or_insert((t.day, t.day));
            e.0 = e.0.min(t.day);
            e.1 = e.1.max(t.day);
        }
        for (acct, (lo, hi)) in file_spans {
            tx.execute(
                "INSERT INTO import_span(account_id, first_day, last_day) VALUES (?1,?2,?3)",
                params![acct, lo, hi],
            )?;
        }
        tx.commit()?;
        Ok(summary)
    }

    /// The stored row for the `copy`-th identical `t` (counting from 0) of an `import_batch`, if
    /// it was added then or by an earlier import of the same rows.
    pub fn imported_id(&self, t: &NewTxn, copy: usize) -> Result<Option<i64>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM txn WHERE dedupe_key=?1",
                [format!("{}#{copy}", import_key(t))],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// Transactions from earlier imports near the dates of `rows`, each of which may stand for
    /// one incoming row. Bank-synced lines are left out: those are reconciled separately.
    fn existing_for_fuzzy(tx: &rusqlite::Transaction, rows: &[NewTxn]) -> Result<Vec<Near>> {
        let (Some(lo), Some(hi)) = (
            rows.iter().map(|r| r.day).min(),
            rows.iter().map(|r| r.day).max(),
        ) else {
            return Ok(vec![]);
        };
        let pad = chrono::Duration::days(crate::dupes::NEAR_DAYS);
        let mut st = tx.prepare(
            "SELECT id, account_id, day, cents, payee FROM txn
             WHERE day BETWEEN ?1 AND ?2 AND external_id IS NULL ORDER BY day, id",
        )?;
        let it = st.query_map(params![lo - pad, hi + pad], |r| {
            Ok(Near {
                id: r.get(0)?,
                account: r.get(1)?,
                day: r.get(2)?,
                cents: r.get(3)?,
                payee: r.get(4)?,
            })
        })?;
        Ok(it.collect::<std::result::Result<_, rusqlite::Error>>()?)
    }

    pub fn get_txn(&self, id: i64) -> Result<Txn> {
        self.conn
            .query_row(
                "SELECT t.id, t.account_id, t.day, t.cents, t.payee, t.memo, c.name, t.stream
                 FROM txn t LEFT JOIN category c ON c.id=t.category_id WHERE t.id=?1",
                [id],
                |r| {
                    Ok(Txn {
                        id: r.get(0)?,
                        account: AccountId(r.get(1)?),
                        day: r.get(2)?,
                        amount: Money::from_cents(r.get(3)?),
                        payee: r.get(4)?,
                        memo: r.get(5)?,
                        category: r.get(6)?,
                        stream: r.get(7)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| DbError::NotFound(format!("transaction {id}")))
    }

    /// Set (or clear, with `None`) a transaction's category.
    /// Save your own note and tags (comma separated) on a transaction.
    pub fn set_txn_note_tags(&self, id: i64, note: &str, tags: &str) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE txn SET note=?1, tags=?2 WHERE id=?3",
            params![note, tags, id],
        )?;
        if n == 0 {
            return Err(DbError::NotFound(format!("transaction {id}")));
        }
        Ok(())
    }

    /// Show the line under `name` instead of the bank's text; `None` goes back to the bank's.
    pub fn set_txn_merchant(&self, id: i64, name: Option<&str>) -> Result<()> {
        let name = name.map(str::trim).filter(|n| !n.is_empty());
        let n = self
            .conn
            .execute("UPDATE txn SET merchant=?1 WHERE id=?2", params![name, id])?;
        if n == 0 {
            return Err(DbError::NotFound(format!("transaction {id}")));
        }
        Ok(())
    }

    /// Leave a line out of (or put it back into) spending, income and budgets. Its money still
    /// counts in the account balance.
    pub fn set_txn_hidden(&self, id: i64, hidden: bool) -> Result<()> {
        let n = self
            .conn
            .execute("UPDATE txn SET hidden=?1 WHERE id=?2", params![hidden, id])?;
        if n == 0 {
            return Err(DbError::NotFound(format!("transaction {id}")));
        }
        Ok(())
    }

    /// Merchant names shown instead of the bank's text, by line id.
    pub fn txn_merchants(&self) -> Result<std::collections::HashMap<i64, String>> {
        let mut st = self
            .conn
            .prepare("SELECT id, merchant FROM txn WHERE merchant IS NOT NULL")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Ids of lines left out of totals.
    pub fn hidden_ids(&self) -> Result<std::collections::HashSet<i64>> {
        let mut st = self.conn.prepare("SELECT id FROM txn WHERE hidden<>0")?;
        let rows = st.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Replace the split of a transaction. An empty list removes the split.
    pub fn set_splits(&self, txn_id: i64, parts: &[(String, i64)]) -> Result<()> {
        let sided: Vec<(String, i64, Option<Side>)> =
            parts.iter().map(|(c, n)| (c.clone(), *n, None)).collect();
        self.set_sided_splits(txn_id, &sided)
    }

    /// As `set_splits`, each part with its own side (`None` follows the line).
    pub fn set_sided_splits(
        &self,
        txn_id: i64,
        parts: &[(String, i64, Option<Side>)],
    ) -> Result<()> {
        // All or nothing: a failure part-way must not leave a half-written split.
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM split WHERE txn_id=?1", [txn_id])?;
        for (cat, cents, side) in parts {
            let cid = self.category_id(cat.trim())?;
            tx.execute(
                "INSERT INTO split(txn_id, category_id, cents, side) VALUES (?1,?2,?3,?4)",
                params![txn_id, cid, cents, side.map(Side::as_str)],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Every split part with its own side (if any) by transaction id, in the order saved.
    #[allow(clippy::type_complexity)]
    pub fn all_sided_splits(
        &self,
    ) -> Result<std::collections::HashMap<i64, Vec<(String, i64, Option<Side>)>>> {
        let mut st = self.conn.prepare(
            "SELECT s.txn_id, c.name, s.cents, s.side FROM split s JOIN category c ON c.id=s.category_id ORDER BY s.id",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })?;
        let mut out: std::collections::HashMap<i64, Vec<(String, i64, Option<Side>)>> =
            Default::default();
        for r in rows {
            let (id, n, c, side) = r?;
            let side = side.map(|s| Side::parse(&s)).transpose()?;
            out.entry(id).or_default().push((n, c, side));
        }
        Ok(out)
    }

    /// Every split part by transaction id, in the order saved.
    pub fn all_splits(&self) -> Result<std::collections::HashMap<i64, Vec<(String, i64)>>> {
        let mut st = self.conn.prepare(
            "SELECT s.txn_id, c.name, s.cents FROM split s JOIN category c ON c.id=s.category_id ORDER BY s.id",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
            ))
        })?;
        let mut out: std::collections::HashMap<i64, Vec<(String, i64)>> = Default::default();
        for r in rows {
            let (id, n, c) = r?;
            out.entry(id).or_default().push((n, c));
        }
        Ok(out)
    }

    /// Notes and tags by transaction id, only for transactions that have either.
    pub fn txn_extras(&self) -> Result<std::collections::HashMap<i64, (String, String)>> {
        let mut st = self
            .conn
            .prepare("SELECT id, note, tags FROM txn WHERE note <> '' OR tags <> ''")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn set_txn_category(&self, id: i64, category: Option<&str>) -> Result<()> {
        let cat = match category {
            Some(c) if !c.trim().is_empty() => Some(self.category_id(c.trim())?),
            _ => None,
        };
        let n = self.conn.execute(
            "UPDATE txn SET category_id=?1 WHERE id=?2",
            params![cat, id],
        )?;
        if n == 0 {
            return Err(DbError::NotFound(format!("transaction {id}")));
        }
        Ok(())
    }

    /// Transactions with no category yet, oldest first.
    pub fn uncategorized_txns(&self) -> Result<Vec<Txn>> {
        let mut st = self.conn.prepare(
            "SELECT t.id, t.account_id, t.day, t.cents, t.payee, t.memo, c.name, t.stream
             FROM txn t LEFT JOIN category c ON c.id=t.category_id
             WHERE t.category_id IS NULL ORDER BY t.day, t.id",
        )?;
        let rows = st.query_map([], |r| {
            Ok(Txn {
                id: r.get(0)?,
                account: AccountId(r.get(1)?),
                day: r.get(2)?,
                amount: Money::from_cents(r.get(3)?),
                payee: r.get(4)?,
                memo: r.get(5)?,
                category: r.get(6)?,
                stream: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Names of every category in the ledger, sorted.
    pub fn category_names(&self) -> Result<Vec<String>> {
        let mut st = self
            .conn
            .prepare("SELECT name FROM category ORDER BY name")?;
        let rows = st.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Every category with its kind and how many lines (transactions and split parts) use it.
    pub fn category_usage(&self) -> Result<Vec<(String, String, i64)>> {
        let mut st = self.conn.prepare(
            "SELECT c.name, c.kind,
                    (SELECT COUNT(*) FROM txn t WHERE t.category_id=c.id)
                  + (SELECT COUNT(*) FROM split s WHERE s.category_id=c.id)
             FROM category c ORDER BY c.name",
        )?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Net amount filed in each category over all time (split parts included). A category made
    /// by filing a line is stored as an expense; a positive net says it is really income.
    pub fn category_net(&self) -> Result<Vec<(String, i64)>> {
        let mut st = self.conn.prepare(
            "SELECT c.name, sum(x.cents) FROM (
               SELECT t.category_id AS cid, t.cents AS cents FROM txn t
                WHERE t.category_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM split s WHERE s.txn_id=t.id)
               UNION ALL SELECT s.category_id, s.cents FROM split s
             ) x JOIN category c ON c.id = x.cid GROUP BY c.name",
        )?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Add a category ("income", "expense" or "transfer"). An existing one keeps its lines and
    /// takes the new kind.
    pub fn add_category(&self, name: &str, kind: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err(DbError::Invalid("name is empty".into()));
        }
        if !["income", "expense", "transfer"].contains(&kind) {
            return Err(DbError::Invalid(format!("unknown kind {kind}")));
        }
        self.conn.execute(
            "INSERT INTO category(name, kind) VALUES (?1, ?2)
             ON CONFLICT(name) DO UPDATE SET kind=excluded.kind",
            params![name, kind],
        )?;
        Ok(())
    }

    /// Rename a category in place: every line that uses it shows the new name. Refused when
    /// the new name is already a category (merge those instead).
    pub fn rename_category(&self, old: &str, new: &str) -> Result<()> {
        let new = new.trim();
        if new.is_empty() {
            return Err(DbError::Invalid("name is empty".into()));
        }
        let taken: Option<i64> = self
            .conn
            .query_row("SELECT id FROM category WHERE name=?1", [new], |r| r.get(0))
            .optional()?;
        if taken.is_some() && old != new {
            return Err(DbError::Invalid(format!("{new} is already a category")));
        }
        // A name only the rules know yet has no row: nothing in the ledger to rename.
        self.conn.execute(
            "UPDATE category SET name=?1 WHERE name=?2",
            params![new, old],
        )?;
        Ok(())
    }

    /// Move every line (and split part) from one category to another and remove the first.
    /// Returns how many lines moved.
    pub fn merge_category(&self, from: &str, into: &str) -> Result<i64> {
        if from == into {
            return Err(DbError::Invalid("choose two different categories".into()));
        }
        let from_id: Option<i64> = self
            .conn
            .query_row("SELECT id FROM category WHERE name=?1", [from], |r| {
                r.get(0)
            })
            .optional()?;
        let Some(from_id) = from_id else {
            return Ok(0);
        };
        let into_id = self.category_id(into.trim())?;
        let tx = self.conn.unchecked_transaction()?;
        let moved = tx.execute(
            "UPDATE txn SET category_id=?1 WHERE category_id=?2",
            params![into_id, from_id],
        )? + tx.execute(
            "UPDATE split SET category_id=?1 WHERE category_id=?2",
            params![into_id, from_id],
        )?;
        tx.execute("DELETE FROM category WHERE id=?1", [from_id])?;
        tx.commit()?;
        Ok(moved as i64)
    }

    /// Mark transactions as cancelled out by a refund (or clear the mark). They stay listed and
    /// still count toward balances, but are left out of income and spending totals.
    pub fn set_netted(&self, ids: &[i64], on: bool) -> Result<()> {
        // All or nothing: half a pair netted would leave one side out of the totals.
        let tx = self.conn.unchecked_transaction()?;
        for id in ids {
            tx.execute("UPDATE txn SET netted=?1 WHERE id=?2", params![on, id])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Mark money coming in as a partial refund (or clear the mark): it counts against
    /// spending, not as income.
    pub fn set_refund(&self, ids: &[i64], on: bool) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        for id in ids {
            tx.execute("UPDATE txn SET refund=?1 WHERE id=?2", params![on, id])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Ids of the transactions marked as partial refunds.
    pub fn refund_ids(&self) -> Result<Vec<i64>> {
        let mut st = self.conn.prepare("SELECT id FROM txn WHERE refund=1")?;
        let rows = st.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Ids of the transactions marked as cancelled out.
    pub fn netted_ids(&self) -> Result<Vec<i64>> {
        let mut st = self.conn.prepare("SELECT id FROM txn WHERE netted=1")?;
        let rows = st.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn txn_count(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT count(*) FROM txn", [], |r| r.get(0))?)
    }

    pub fn balance(&self, account: AccountId) -> Result<Money> {
        let c: i64 = self.conn.query_row(
            "SELECT coalesce(sum(cents),0) FROM txn WHERE account_id=?1",
            [account.0],
            |r| r.get(0),
        )?;
        Ok(Money::from_cents(c))
    }

    /// Day of the earliest transaction, if there are any.
    pub fn first_txn_day(&self) -> Result<Option<NaiveDate>> {
        let d: Option<NaiveDate> = self
            .conn
            .query_row("SELECT min(day) FROM txn", [], |r| r.get(0))?;
        Ok(d)
    }

    /// Every account's name and kind by id, closed ones included.
    pub fn account_labels(&self) -> Result<std::collections::HashMap<i64, (String, String)>> {
        let mut st = self.conn.prepare("SELECT id, name, kind FROM account")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, (r.get(1)?, r.get(2)?))))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// The lines with these ids, oldest first.
    pub fn txns_by_ids(&self, ids: &[i64]) -> Result<Vec<Txn>> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let list = ids
            .iter()
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let mut st = self.conn.prepare(&format!(
            "SELECT t.id, t.account_id, t.day, t.cents, t.payee, t.memo, c.name, t.stream
             FROM txn t LEFT JOIN category c ON c.id=t.category_id
             WHERE t.id IN ({list}) ORDER BY t.day, t.id"
        ))?;
        let rows = st.query_map([], |r| {
            Ok(Txn {
                id: r.get(0)?,
                account: AccountId(r.get(1)?),
                day: r.get(2)?,
                amount: Money::from_cents(r.get(3)?),
                payee: r.get(4)?,
                memo: r.get(5)?,
                category: r.get(6)?,
                stream: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn txns_between(&self, from: NaiveDate, to: NaiveDate) -> Result<Vec<Txn>> {
        let mut st = self.conn.prepare(
            "SELECT t.id, t.account_id, t.day, t.cents, t.payee, t.memo, c.name, t.stream
             FROM txn t LEFT JOIN category c ON c.id=t.category_id
             WHERE t.day BETWEEN ?1 AND ?2 ORDER BY t.day, t.id",
        )?;
        let rows = st.query_map(params![from, to], |r| {
            Ok(Txn {
                id: r.get(0)?,
                account: AccountId(r.get(1)?),
                day: r.get(2)?,
                amount: Money::from_cents(r.get(3)?),
                payee: r.get(4)?,
                memo: r.get(5)?,
                category: r.get(6)?,
                stream: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Income, spending and net per period of `grain` for periods overlapping [from, to].
    /// Periods with no activity are returned as zeros so charts have no gaps.
    pub fn totals(&self, from: NaiveDate, to: NaiveDate, grain: Grain) -> Result<Vec<PeriodTotal>> {
        self.side_totals(from, to, grain, None)
    }

    /// As `totals`, counting only lines (and split parts) on `side`; `None` counts everything.
    pub fn side_totals(
        &self,
        from: NaiveDate,
        to: NaiveDate,
        grain: Grain,
        side: Option<Side>,
    ) -> Result<Vec<PeriodTotal>> {
        let col = grain_col(grain);
        // A split line counts by its parts, as in `category_totals`: Transfer parts are money
        // moved between your own accounts and count for nothing, the rest count.
        let sql = format!(
            "SELECT k, coalesce(sum(CASE WHEN cents>0 AND refund=0 THEN cents END),0), coalesce(sum(CASE WHEN cents<0 OR refund=1 THEN cents END),0), count(DISTINCT id)
             FROM (
               SELECT t.id AS id, t.{col} AS k, t.cents AS cents, t.refund AS refund FROM txn t
                WHERE t.day BETWEEN ?1 AND ?2 AND {NOT_TRANSFER}
                  AND NOT EXISTS (SELECT 1 FROM split s WHERE s.txn_id=t.id)
                  AND (?3 IS NULL OR {TXN_SIDE} = ?3)
               UNION ALL
               SELECT t.id, t.{col}, s.cents, t.refund FROM split s JOIN txn t ON t.id=s.txn_id
                JOIN category c ON c.id=s.category_id
                WHERE t.day BETWEEN ?1 AND ?2 AND t.netted = 0 AND t.hidden = 0 AND c.name <> 'Transfer'
                  AND (?3 IS NULL OR {PART_SIDE} = ?3)
             ) GROUP BY k"
        );
        let mut st = self.conn.prepare(&sql)?;
        let mut found: std::collections::HashMap<String, (i64, i64, i64)> = Default::default();
        let first = PeriodKey::containing(grain, from);
        let last = PeriodKey::containing(grain, to);
        // Query whole periods so partial first/last periods are complete.
        let rows = st.query_map(
            params![first.start, last.end(), side.map(Side::as_str)],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            },
        )?;
        for r in rows {
            let (k, inc, sp, n) = r?;
            found.insert(k, (inc, sp, n));
        }
        Ok(PeriodKey::range(grain, from, to)
            .into_iter()
            .map(|p| {
                let k = p.to_string();
                let (inc, sp, n) = found.get(&k).copied().unwrap_or((0, 0, 0));
                PeriodTotal {
                    period: k,
                    income: Money::from_cents(inc),
                    spending: Money::from_cents(-sp),
                    net: Money::from_cents(inc + sp),
                    count: n,
                }
            })
            .collect())
    }

    /// Spending on each day in [from, to] that had any, counted as `totals` counts it
    /// (transfers, hidden and netted lines left out, splits by their parts).
    pub fn daily_spending(&self, from: NaiveDate, to: NaiveDate) -> Result<Vec<(String, i64)>> {
        let sql = format!(
            "SELECT k, coalesce(sum(CASE WHEN cents<0 OR refund=1 THEN cents END),0)
             FROM (
               SELECT t.day AS k, t.cents AS cents, t.refund AS refund FROM txn t
                WHERE t.day BETWEEN ?1 AND ?2 AND {NOT_TRANSFER}
                  AND NOT EXISTS (SELECT 1 FROM split s WHERE s.txn_id=t.id)
               UNION ALL
               SELECT t.day, s.cents, t.refund FROM split s JOIN txn t ON t.id=s.txn_id
                JOIN category c ON c.id=s.category_id
                WHERE t.day BETWEEN ?1 AND ?2 AND t.netted = 0 AND t.hidden = 0 AND c.name <> 'Transfer'
             ) GROUP BY k ORDER BY k"
        );
        let mut st = self.conn.prepare(&sql)?;
        let rows = st.query_map(params![from, to], |r| {
            Ok((r.get::<_, String>(0)?, -r.get::<_, i64>(1)?))
        })?;
        Ok(rows.collect::<std::result::Result<Vec<_>, _>>()?)
    }

    /// Totals by category for one period.
    pub fn category_totals(
        &self,
        period: PeriodKey,
        metric: Metric,
    ) -> Result<Vec<(String, Money)>> {
        self.side_category_totals(period, metric, None)
    }

    /// As `category_totals`, counting only lines (and split parts) on `side`.
    pub fn side_category_totals(
        &self,
        period: PeriodKey,
        metric: Metric,
        side: Option<Side>,
    ) -> Result<Vec<(String, Money)>> {
        let col = grain_col(period.grain);
        // A partial refund counts against spending in its category, never as income.
        let (cmp, sign) = match metric {
            Metric::Spending => ("(t.cents < 0 OR t.refund = 1)", -1),
            Metric::Income => ("(t.cents > 0 AND t.refund = 0)", 1),
        };
        let sql = format!(
            "SELECT name, sum(cents) FROM (
               SELECT coalesce(c.name,'Uncategorized') AS name, t.cents AS cents FROM txn t LEFT JOIN category c ON c.id=t.category_id
                WHERE t.{col}=?1 AND {cmp} AND t.netted=0 AND t.hidden=0 AND NOT EXISTS (SELECT 1 FROM split s WHERE s.txn_id=t.id)
                  AND (?2 IS NULL OR {TXN_SIDE} = ?2)
               UNION ALL
               SELECT c.name, s.cents FROM split s JOIN txn t ON t.id=s.txn_id JOIN category c ON c.id=s.category_id
                WHERE t.{col}=?1 AND {cmp} AND t.netted=0 AND t.hidden=0
                  AND (?2 IS NULL OR {PART_SIDE} = ?2)
             ) WHERE name <> 'Transfer' GROUP BY 1 ORDER BY sum(cents) * {sign} DESC, 1"
        );
        let mut st = self.conn.prepare(&sql)?;
        let rows = st.query_map(params![period.to_string(), side.map(Side::as_str)], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })?;
        let mut out = vec![];
        for r in rows {
            let (n, c) = r?;
            out.push((n, Money::from_cents(c * sign)));
        }
        Ok(out)
    }

    /// Lines that are netted out (a matched transfer, duplicate or cancelled pair) or marked as
    /// a refund, by id: `(netted, refund)`. Lines with neither are left out.
    pub fn txn_flags(&self) -> Result<std::collections::HashMap<i64, (bool, bool)>> {
        let mut st = self
            .conn
            .prepare("SELECT id, netted, refund FROM txn WHERE netted <> 0 OR refund <> 0")?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)? != 0,
                r.get::<_, i64>(2)? != 0,
            ))
        })?;
        let mut out = std::collections::HashMap::new();
        for r in rows {
            let (id, n, f) = r?;
            out.insert(id, (n, f));
        }
        Ok(out)
    }

    pub fn add_person(&self, name: &str, birth: NaiveDate, dependent: bool) -> Result<i64> {
        if name.trim().is_empty() {
            return Err(DbError::Invalid("name is empty".into()));
        }
        self.conn.execute(
            "INSERT INTO person(name, birth_date, dependent) VALUES (?1,?2,?3)",
            params![name, birth, dependent],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn people(&self) -> Result<Vec<fin_core::Person>> {
        let mut st = self
            .conn
            .prepare("SELECT id, name, birth_date, dependent FROM person ORDER BY id")?;
        let rows = st.query_map([], |r| {
            Ok(fin_core::Person {
                id: r.get::<_, i64>(0)?.to_string(),
                name: r.get(1)?,
                birth_date: r.get(2)?,
                is_dependent: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }
}

/// An already-stored transaction that an incoming row might duplicate.
struct Near {
    id: i64,
    account: i64,
    day: NaiveDate,
    cents: i64,
    payee: String,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ImportSummary {
    pub added: usize,
    pub skipped: usize,
}

/// The four period keys stored on every transaction row.
pub(crate) struct PeriodKeys {
    pub week: String,
    pub month: String,
    pub quarter: String,
    pub year: String,
}

impl PeriodKeys {
    pub(crate) fn of(day: NaiveDate) -> Self {
        PeriodKeys {
            week: PeriodKey::containing(Grain::Week, day).to_string(),
            month: PeriodKey::containing(Grain::Month, day).to_string(),
            quarter: PeriodKey::containing(Grain::Quarter, day).to_string(),
            year: PeriodKey::containing(Grain::Year, day).to_string(),
        }
    }
}
