//! The AI usage log: one row per model call, local or cloud. Only metadata is stored (when, which
//! feature and task, which model, token counts, how long, whether it worked, estimated cost), never
//! the prompt or the answer, and it lives in the same encrypted database as everything else.
use crate::{Db, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};

/// How long rows are kept, in days. Older rows are removed when new ones are added.
pub const KEEP_DAYS: i64 = 730;
/// The most rows kept, whatever their age.
pub const KEEP_ROWS: i64 = 50_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AiCall {
    /// Local time, `YYYY-MM-DD HH:MM:SS`. The day is its first ten characters.
    pub at: String,
    pub feature: String,
    pub task: String,
    /// `local` or `cloud`.
    pub engine: String,
    /// Who ran it: `Built-in model`, `Local server` or `Turtle AI cloud`.
    pub provider: String,
    pub model: String,
    pub input_tokens: u32,
    pub output_tokens: u32,
    /// True when the token counts were worked out from the text's length rather than reported.
    pub tokens_estimated: bool,
    pub millis: u64,
    pub ok: bool,
    /// A short code such as `OFFLINE` or `INVALID`; never message text.
    pub error_code: Option<String>,
    /// Estimated cost in millionths of a US dollar (cloud calls only).
    pub cost_micros: Option<i64>,
    /// Turtle AI credits charged (cloud calls only).
    pub credits: Option<u32>,
}

/// What totals are grouped by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Day,
    Month,
    Feature,
    Model,
}

impl Group {
    fn column(self) -> &'static str {
        match self {
            Group::Day => "day",
            Group::Month => "substr(day, 1, 7)",
            Group::Feature => "feature",
            Group::Model => "CASE WHEN model = '' THEN provider ELSE model END",
        }
    }
}

/// Totals for one group key and engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AiTotals {
    /// The day (`YYYY-MM-DD`), month (`YYYY-MM`), feature or model.
    pub key: String,
    /// `local` or `cloud`.
    pub engine: String,
    pub calls: u64,
    pub failed: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub millis: u64,
    pub cost_micros: i64,
    pub credits: u64,
    /// Some of the token counts were estimated.
    pub estimated: bool,
}

fn row_to_call(r: &rusqlite::Row<'_>) -> rusqlite::Result<AiCall> {
    Ok(AiCall {
        at: r.get(0)?,
        feature: r.get(1)?,
        task: r.get(2)?,
        engine: r.get(3)?,
        provider: r.get(4)?,
        model: r.get(5)?,
        input_tokens: r.get::<_, i64>(6)?.clamp(0, u32::MAX as i64) as u32,
        output_tokens: r.get::<_, i64>(7)?.clamp(0, u32::MAX as i64) as u32,
        tokens_estimated: r.get::<_, i64>(8)? != 0,
        millis: r.get::<_, i64>(9)?.max(0) as u64,
        ok: r.get::<_, i64>(10)? != 0,
        error_code: r.get(11)?,
        cost_micros: r.get(12)?,
        credits: r
            .get::<_, Option<i64>>(13)?
            .map(|c| c.clamp(0, u32::MAX as i64) as u32),
    })
}

const COLUMNS: &str = "at, feature, task, engine, provider, model, input_tokens, output_tokens, tokens_estimated, millis, ok, error_code, cost_micros, credits";

impl Db {
    /// Add calls to the log, then drop rows past [`KEEP_DAYS`] (counted from the newest call) or
    /// beyond [`KEEP_ROWS`].
    pub fn add_ai_calls(&self, calls: &[AiCall]) -> Result<()> {
        if calls.is_empty() {
            return Ok(());
        }
        let tx = self.conn.unchecked_transaction()?;
        {
            let mut stmt = tx.prepare(&format!(
                "INSERT INTO ai_call(day, {COLUMNS}) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)"
            ))?;
            for c in calls {
                let engine = if c.engine == "cloud" {
                    "cloud"
                } else {
                    "local"
                };
                let day: String = c.at.chars().take(10).collect();
                stmt.execute(params![
                    day,
                    c.at,
                    c.feature,
                    c.task,
                    engine,
                    c.provider,
                    c.model,
                    c.input_tokens as i64,
                    c.output_tokens as i64,
                    c.tokens_estimated as i64,
                    c.millis.min(i64::MAX as u64) as i64,
                    c.ok as i64,
                    c.error_code,
                    c.cost_micros,
                    c.credits.map(i64::from),
                ])?;
            }
        }
        tx.execute(
            "DELETE FROM ai_call WHERE day < (SELECT date(max(day), ?1) FROM ai_call)",
            [format!("-{KEEP_DAYS} days")],
        )?;
        tx.execute(
            "DELETE FROM ai_call WHERE id <= (SELECT max(id) FROM ai_call) - ?1",
            [KEEP_ROWS],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// The newest calls first, at most `limit`.
    pub fn recent_ai_calls(&self, limit: usize) -> Result<Vec<AiCall>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM ai_call ORDER BY at DESC, id DESC LIMIT ?1"
        ))?;
        let rows = stmt
            .query_map([limit.min(i64::MAX as usize) as i64], row_to_call)?
            .collect::<std::result::Result<_, rusqlite::Error>>()?;
        Ok(rows)
    }

    /// Totals per group key and engine for calls on days `from..=to` (`YYYY-MM-DD`), sorted by key.
    pub fn ai_call_totals(&self, group: Group, from: &str, to: &str) -> Result<Vec<AiTotals>> {
        let col = group.column();
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {col} AS k, engine, count(*), sum(ok = 0), sum(input_tokens), sum(output_tokens),
                    sum(millis), coalesce(sum(cost_micros), 0), coalesce(sum(credits), 0),
                    max(tokens_estimated)
             FROM ai_call WHERE day >= ?1 AND day <= ?2
             GROUP BY k, engine ORDER BY k, engine"
        ))?;
        let rows = stmt
            .query_map([from, to], |r| {
                let n =
                    |i: usize| -> rusqlite::Result<u64> { Ok(r.get::<_, i64>(i)?.max(0) as u64) };
                Ok(AiTotals {
                    key: r.get(0)?,
                    engine: r.get(1)?,
                    calls: n(2)?,
                    failed: n(3)?,
                    input_tokens: n(4)?,
                    output_tokens: n(5)?,
                    millis: n(6)?,
                    cost_micros: r.get(7)?,
                    credits: n(8)?,
                    estimated: r.get::<_, i64>(9)? != 0,
                })
            })?
            .collect::<std::result::Result<_, rusqlite::Error>>()?;
        Ok(rows)
    }

    /// The first day with a logged call, if any.
    pub fn first_ai_call_day(&self) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT min(day) FROM ai_call", [], |r| r.get(0))?)
    }

    /// Forget the whole log.
    pub fn clear_ai_calls(&self) -> Result<()> {
        self.conn.execute("DELETE FROM ai_call", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(at: &str, feature: &str, engine: &str, inp: u32, out: u32) -> AiCall {
        AiCall {
            at: at.into(),
            feature: feature.into(),
            task: "whatif".into(),
            engine: engine.into(),
            provider: if engine == "cloud" {
                "Turtle AI cloud"
            } else {
                "Built-in model"
            }
            .into(),
            model: if engine == "cloud" { "haiku" } else { "" }.into(),
            input_tokens: inp,
            output_tokens: out,
            millis: 1200,
            ok: true,
            cost_micros: (engine == "cloud").then_some(60),
            credits: (engine == "cloud").then_some(1),
            ..AiCall::default()
        }
    }

    #[test]
    fn an_empty_log_has_no_totals_and_no_first_day() {
        let db = Db::open_in_memory().unwrap();
        assert!(db.recent_ai_calls(10).unwrap().is_empty());
        assert!(db
            .ai_call_totals(Group::Day, "2000-01-01", "2100-01-01")
            .unwrap()
            .is_empty());
        assert_eq!(db.first_ai_call_day().unwrap(), None);
    }

    #[test]
    fn calls_round_trip_newest_first() {
        let db = Db::open_in_memory().unwrap();
        let mut failed = call("2026-12-16 10:00:00", "assistant", "cloud", 80, 20);
        failed.ok = false;
        failed.error_code = Some("OFFLINE".into());
        failed.tokens_estimated = true;
        db.add_ai_calls(&[
            call("2026-12-15 09:00:00", "explain", "local", 100, 40),
            failed.clone(),
        ])
        .unwrap();
        let rows = db.recent_ai_calls(10).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], failed);
        assert_eq!(rows[1].feature, "explain");
        assert_eq!(db.recent_ai_calls(1).unwrap().len(), 1);
        assert_eq!(
            db.first_ai_call_day().unwrap().as_deref(),
            Some("2026-12-15")
        );
    }

    #[test]
    fn totals_group_by_day_month_feature_and_model_per_engine() {
        let db = Db::open_in_memory().unwrap();
        db.add_ai_calls(&[
            call("2026-11-30 23:59:00", "assistant", "local", 100, 10),
            call("2026-12-01 08:00:00", "assistant", "cloud", 200, 20),
            call("2026-12-01 09:00:00", "assistant", "cloud", 300, 30),
            call("2026-12-02 09:00:00", "categorize", "local", 50, 5),
        ])
        .unwrap();
        let days = db
            .ai_call_totals(Group::Day, "2026-12-01", "2026-12-31")
            .unwrap();
        assert_eq!(days.len(), 2, "November is outside the range");
        assert_eq!(days[0].key, "2026-12-01");
        assert_eq!(days[0].engine, "cloud");
        assert_eq!(
            (days[0].calls, days[0].input_tokens, days[0].output_tokens),
            (2, 500, 50)
        );
        assert_eq!((days[0].cost_micros, days[0].credits), (120, 2));
        let months = db
            .ai_call_totals(Group::Month, "2026-01-01", "2026-12-31")
            .unwrap();
        let keys: Vec<_> = months
            .iter()
            .map(|m| (m.key.as_str(), m.engine.as_str()))
            .collect();
        assert_eq!(
            keys,
            [
                ("2026-11", "local"),
                ("2026-12", "cloud"),
                ("2026-12", "local")
            ]
        );
        let features = db
            .ai_call_totals(Group::Feature, "2026-01-01", "2026-12-31")
            .unwrap();
        assert_eq!(
            features
                .iter()
                .filter(|f| f.key == "assistant")
                .map(|f| f.calls)
                .sum::<u64>(),
            3
        );
        let models = db
            .ai_call_totals(Group::Model, "2026-01-01", "2026-12-31")
            .unwrap();
        assert!(models.iter().any(|m| m.key == "haiku"));
        assert!(
            models.iter().any(|m| m.key == "Built-in model"),
            "no model name falls back to the provider"
        );
    }

    #[test]
    fn failures_are_counted() {
        let db = Db::open_in_memory().unwrap();
        let mut bad = call("2026-12-01 08:00:00", "assistant", "local", 10, 0);
        bad.ok = false;
        db.add_ai_calls(&[
            bad,
            call("2026-12-01 08:01:00", "assistant", "local", 10, 1),
        ])
        .unwrap();
        let t = db
            .ai_call_totals(Group::Feature, "2026-12-01", "2026-12-01")
            .unwrap();
        assert_eq!((t[0].calls, t[0].failed), (2, 1));
    }

    #[test]
    fn old_rows_are_dropped() {
        let db = Db::open_in_memory().unwrap();
        db.add_ai_calls(&[call("2023-01-01 08:00:00", "assistant", "local", 1, 1)])
            .unwrap();
        db.add_ai_calls(&[call("2026-12-01 08:00:00", "assistant", "local", 1, 1)])
            .unwrap();
        let rows = db.recent_ai_calls(10).unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].at.starts_with("2026"));
    }

    #[test]
    fn clearing_and_erasing_empty_the_log() {
        let db = Db::open_in_memory().unwrap();
        db.add_ai_calls(&[call("2026-12-01 08:00:00", "assistant", "local", 1, 1)])
            .unwrap();
        db.clear_ai_calls().unwrap();
        assert!(db.recent_ai_calls(10).unwrap().is_empty());
        db.add_ai_calls(&[call("2026-12-01 08:00:00", "assistant", "local", 1, 1)])
            .unwrap();
        db.erase_personal_data(&[]).unwrap();
        assert!(db.recent_ai_calls(10).unwrap().is_empty());
    }
}
