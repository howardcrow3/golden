//! The optional personal and business split. Off until the person turns on "I have a
//! business"; with it off every screen works exactly as before.
use crate::{grain_of, parse_day, App, CategoryRow, PeriodRow};
use chrono::NaiveDate;
use fin_core::PeriodKey;
use fin_db::ledger::{AccountId, Metric};
use fin_db::sides::Side;

/// Setting key for the "I have a business" switch.
pub const BUSINESS_KEY: &str = "business_enabled";

/// `"personal"`, `"business"`, or empty / `"all"` for everything.
pub fn side_filter(side: Option<&str>) -> Result<Option<Side>, String> {
    match side.map(str::trim) {
        None | Some("") | Some("all") => Ok(None),
        Some(s) => Side::parse(s)
            .map(Some)
            .map_err(|_| format!("Unknown side {s:?}.")),
    }
}

impl App {
    pub fn business_enabled(&self) -> bool {
        matches!(self.db.get_setting(BUSINESS_KEY), Ok(Some(v)) if v == "1")
    }

    /// Turn the business side on or off. Turning it off keeps every side already set, so
    /// turning it on again brings them back.
    pub fn set_business_enabled(&self, on: bool) -> Result<(), String> {
        self.require_edit()?;
        self.db
            .set_setting(BUSINESS_KEY, if on { "1" } else { "0" })
            .map_err(|e| e.to_string())
    }

    /// Put an account (and every line in it without a side of its own) on a side.
    pub fn set_account_side(&self, account_id: i64, side: &str) -> Result<(), String> {
        self.require_edit()?;
        let side = Side::parse(side).map_err(|_| format!("Unknown side {side:?}."))?;
        self.db
            .set_account_side(AccountId(account_id), side)
            .map_err(|_| "No such account.".to_string())
    }

    /// Put one line on a side by hand; an empty side makes it follow its account again.
    pub fn set_txn_side(&self, txn_id: i64, side: &str) -> Result<(), String> {
        self.require_edit()?;
        let side = side_filter(Some(side))?;
        let txn = self
            .db
            .get_txn(txn_id)
            .map_err(|_| "No such transaction.".to_string())?;
        self.ensure_open(txn.day)?;
        self.db
            .set_txn_side(txn_id, side)
            .map_err(|_| "No such transaction.".to_string())
    }

    /// As `cash_flow`, for one side. With the switch off the side is ignored.
    pub fn side_cash_flow(
        &self,
        from: NaiveDate,
        to: NaiveDate,
        grain: &str,
        side: Option<&str>,
    ) -> Result<Vec<PeriodRow>, String> {
        let side = self.active_side(side)?;
        let g = grain_of(grain)?;
        Ok(self
            .db
            .side_totals(from, to, g, side)
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|p| PeriodRow {
                period: p.period,
                income_cents: p.income.cents(),
                spending_cents: p.spending.cents(),
                net_cents: p.net.cents(),
                count: p.count,
            })
            .collect())
    }

    /// As `categories`, for one side. With the switch off the side is ignored.
    pub fn side_categories(
        &self,
        day: NaiveDate,
        grain: &str,
        income: bool,
        side: Option<&str>,
    ) -> Result<Vec<CategoryRow>, String> {
        let side = self.active_side(side)?;
        let p = PeriodKey::containing(grain_of(grain)?, day);
        let metric = if income {
            Metric::Income
        } else {
            Metric::Spending
        };
        Ok(self
            .db
            .side_category_totals(p, metric, side)
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(category, m)| CategoryRow {
                category,
                cents: m.cents(),
            })
            .collect())
    }

    pub fn side_cash_flow_str(
        &self,
        from: &str,
        to: &str,
        grain: &str,
        side: Option<&str>,
    ) -> Result<Vec<PeriodRow>, String> {
        self.side_cash_flow(parse_day(from)?, parse_day(to)?, grain, side)
    }

    pub fn side_categories_str(
        &self,
        day: &str,
        grain: &str,
        income: bool,
        side: Option<&str>,
    ) -> Result<Vec<CategoryRow>, String> {
        self.side_categories(parse_day(day)?, grain, income, side)
    }

    fn active_side(&self, side: Option<&str>) -> Result<Option<Side>, String> {
        let side = side_filter(side)?;
        Ok(if self.business_enabled() { side } else { None })
    }
}
