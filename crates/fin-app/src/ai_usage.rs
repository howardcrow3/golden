//! Settings, Usage: what Golden's AI has run, from the usage log in the encrypted database
//! (see [`crate::activity`]). Totals by day, month, feature and model, local against cloud, and
//! the latest calls. Only metadata is in the log, never prompts, answers or financial data.
use crate::App;
use chrono::{Datelike, Duration, NaiveDate};
use fin_db::ai_calls::{AiCall, AiTotals, Group};
use serde::Serialize;

/// The latest calls shown under the totals.
pub const RECENT: usize = 50;

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct UsageSummary {
    pub calls: u64,
    pub failed: u64,
    pub local_calls: u64,
    pub cloud_calls: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub local_tokens: u64,
    pub cloud_tokens: u64,
    pub millis: u64,
    pub cost_micros: i64,
    pub credits: u64,
    /// Some token counts were estimated from text length.
    pub estimated: bool,
}

impl UsageSummary {
    fn add(&mut self, t: &AiTotals) {
        self.calls += t.calls;
        self.failed += t.failed;
        let tokens = t.input_tokens + t.output_tokens;
        if t.engine == "cloud" {
            self.cloud_calls += t.calls;
            self.cloud_tokens += tokens;
        } else {
            self.local_calls += t.calls;
            self.local_tokens += tokens;
        }
        self.input_tokens += t.input_tokens;
        self.output_tokens += t.output_tokens;
        self.millis += t.millis;
        self.cost_micros += t.cost_micros;
        self.credits += t.credits;
        self.estimated |= t.estimated;
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiUsage {
    /// The days covered, `YYYY-MM-DD`, both included.
    pub from: String,
    pub to: String,
    /// Where AI runs now: `local`, `cloud`, `off`, or empty before it is set up.
    pub ai_mode: String,
    /// Nothing leaves this computer, so every AI call is local.
    pub private_mode: bool,
    pub total: UsageSummary,
    /// One row per day and engine in the range.
    pub by_day: Vec<AiTotals>,
    /// One row per month and engine, for the twelve months up to `to`.
    pub by_month: Vec<AiTotals>,
    pub by_feature: Vec<AiTotals>,
    pub by_model: Vec<AiTotals>,
    /// Newest first, across all time.
    pub recent: Vec<AiCall>,
    /// The first day anything was logged.
    pub first_day: Option<String>,
}

impl App {
    /// Write this session's AI runs to the database. Calls that can't be written are kept and
    /// tried again next time.
    pub fn flush_ai_usage(&self) -> Result<(), String> {
        let calls = self.activity.take_pending();
        if calls.is_empty() {
            return Ok(());
        }
        if let Err(e) = self.db.add_ai_calls(&calls) {
            self.activity.restore_pending(calls);
            return Err(e.to_string());
        }
        Ok(())
    }

    /// True when there are AI runs not yet written to the database.
    pub fn ai_usage_pending(&self) -> bool {
        self.activity.has_pending()
    }

    /// Usage for the `days` days up to today (1 to 3,660).
    pub fn ai_usage(&self, days: u32) -> Result<AiUsage, String> {
        self.flush_ai_usage()?;
        let today = (self.clock)();
        let days = days.clamp(1, 3660);
        let from = today - Duration::days(i64::from(days) - 1);
        let (f, t) = (
            from.format("%Y-%m-%d").to_string(),
            today.format("%Y-%m-%d").to_string(),
        );
        let year_ago = NaiveDate::from_ymd_opt(today.year() - 1, today.month(), 1)
            .map(|d| d + chrono::Months::new(1))
            .unwrap_or(today);
        let e = |e: fin_db::DbError| e.to_string();
        let by_day = self.db.ai_call_totals(Group::Day, &f, &t).map_err(e)?;
        let mut total = UsageSummary::default();
        by_day.iter().for_each(|d| total.add(d));
        let ai = self.ai_settings()?;
        Ok(AiUsage {
            by_month: self
                .db
                .ai_call_totals(Group::Month, &year_ago.format("%Y-%m-%d").to_string(), &t)
                .map_err(e)?,
            by_feature: self.db.ai_call_totals(Group::Feature, &f, &t).map_err(e)?,
            by_model: self.db.ai_call_totals(Group::Model, &f, &t).map_err(e)?,
            recent: self.db.recent_ai_calls(RECENT).map_err(e)?,
            first_day: self.db.first_ai_call_day().map_err(e)?,
            private_mode: self.connections()?.private,
            ai_mode: ai.mode,
            total,
            by_day,
            from: f,
            to: t,
        })
    }

    /// Forget the usage history (this session's list too).
    pub fn clear_ai_usage(&self) -> Result<(), String> {
        self.activity.clear();
        self.db.clear_ai_calls().map_err(|e| e.to_string())
    }
}
