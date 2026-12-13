//! Yearly investment returns beside the S&P 500 (INV-02).
//!
//! Statements show trades and deposits but not what the holdings were worth, so you enter each
//! year's ending value from your year-end statements. Money you added (or took out) is filled in
//! from transfers into your investment and retirement accounts, and you can change it. The return
//! uses the Modified Dietz method: gain ÷ (start + half of what was added), so a deposit in the
//! middle of the year is not counted as growth. The S&P 500 figures (with dividends) come from
//! the bundled history in fin-plan.
use crate::App;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

const KEY: &str = "portfolio_years";

/// What you entered for one year.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PortfolioYear {
    pub year: i32,
    /// Value on January 1; left out, it is the year before's ending value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_cents: Option<i64>,
    /// Value on December 31 (or today, for the year in progress).
    pub end_cents: i64,
    /// Money put in during the year, less money taken out.
    pub added_cents: i64,
}

/// One year's result, with the market beside it.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct YearReturn {
    pub year: i32,
    pub start_cents: i64,
    pub end_cents: i64,
    pub added_cents: i64,
    /// Growth in dollars: end − start − added.
    pub gain_cents: i64,
    /// Your return as a fraction (0.12 is 12%); None when nothing was invested.
    pub return_rate: Option<f64>,
    /// The S&P 500 with dividends that year; None when the bundled data stops earlier.
    pub sp500_rate: Option<f64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReturnsReport {
    pub years: Vec<YearReturn>,
    /// Compounded over every year that has both figures.
    pub yours_total: Option<f64>,
    pub sp500_total: Option<f64>,
    /// The last year the bundled S&P 500 data covers.
    pub data_through: i32,
}

/// Modified Dietz return: gain over start plus half the money added.
pub fn dietz(start: i64, end: i64, added: i64) -> Option<f64> {
    let base = start as f64 + added as f64 / 2.0;
    if base <= 0.0 {
        return None;
    }
    Some((end - start - added) as f64 / base)
}

impl App {
    pub fn portfolio_years(&self) -> Result<Vec<PortfolioYear>, String> {
        let mut v: Vec<PortfolioYear> = match self.db.get_setting(KEY).map_err(|e| e.to_string())? {
            Some(s) => serde_json::from_str(&s)
                .map_err(|e| format!("yearly values are unreadable: {e}"))?,
            None => vec![],
        };
        v.sort_by_key(|y| y.year);
        Ok(v)
    }

    fn store_years(&self, years: &[PortfolioYear]) -> Result<(), String> {
        self.db
            .set_setting(
                KEY,
                &serde_json::to_string(years).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())
    }

    /// Save a year's values, replacing what that year had.
    pub fn set_portfolio_year(&self, y: PortfolioYear) -> Result<ReturnsReport, String> {
        self.require_edit()?;
        use chrono::Datelike;
        let this_year = (self.clock)().year();
        if y.year < 1900 || y.year > this_year {
            return Err(format!("Choose a year from 1900 to {this_year}."));
        }
        if y.end_cents < 0 || y.start_cents.is_some_and(|s| s < 0) {
            return Err("A value can't be negative.".into());
        }
        let limit = 100_000_000_000_i64;
        if y.end_cents > limit || y.added_cents.abs() > limit || y.start_cents.unwrap_or(0) > limit
        {
            return Err("That amount is too large.".into());
        }
        let mut years = self.portfolio_years()?;
        years.retain(|x| x.year != y.year);
        years.push(y);
        years.sort_by_key(|x| x.year);
        self.store_years(&years)?;
        self.yearly_returns()
    }

    pub fn remove_portfolio_year(&self, year: i32) -> Result<ReturnsReport, String> {
        self.require_edit()?;
        let mut years = self.portfolio_years()?;
        years.retain(|x| x.year != year);
        self.store_years(&years)?;
        self.yearly_returns()
    }

    /// Money moved into (less out of) investment and retirement accounts during a year, from
    /// lines filed as transfers or contributions. Trades, dividends and fees inside the account
    /// are growth, not money added, so they are left out.
    pub fn suggested_added(&self, year: i32) -> Result<i64, String> {
        let (Some(from), Some(to)) = (
            NaiveDate::from_ymd_opt(year, 1, 1),
            NaiveDate::from_ymd_opt(year, 12, 31),
        ) else {
            return Err("Choose a real year.".into());
        };
        let investment: std::collections::HashSet<i64> = self
            .db
            .accounts()
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|a| crate::is_investment_kind(&a.2))
            .map(|a| a.0 .0)
            .collect();
        Ok(self
            .db
            .txns_between(from, to)
            .map_err(|e| e.to_string())?
            .iter()
            .filter(|t| investment.contains(&t.account.0))
            .filter(|t| {
                t.category.as_deref().is_some_and(|c| {
                    c.eq_ignore_ascii_case(crate::transfers::CATEGORY)
                        || c.to_ascii_lowercase().contains("contribution")
                })
            })
            .map(|t| t.amount.cents())
            .sum())
    }

    /// Each entered year's return beside the S&P 500's, oldest first.
    pub fn yearly_returns(&self) -> Result<ReturnsReport, String> {
        let history = fin_plan::backtest::history();
        let data_through = history.last().map(|h| h.year).unwrap_or(0);
        let market = |year: i32| history.iter().find(|h| h.year == year).map(|h| h.stocks);
        let mut out = vec![];
        let mut prev_end: Option<(i32, i64)> = None;
        for y in self.portfolio_years()? {
            // The year before's end carries over only when it is the year just before.
            let carried = prev_end.filter(|(py, _)| *py == y.year - 1).map(|(_, e)| e);
            let start = y.start_cents.or(carried);
            prev_end = Some((y.year, y.end_cents));
            let Some(start) = start else {
                // The first year needs a starting value; show it without a rate.
                out.push(YearReturn {
                    year: y.year,
                    start_cents: 0,
                    end_cents: y.end_cents,
                    added_cents: y.added_cents,
                    gain_cents: 0,
                    return_rate: None,
                    sp500_rate: market(y.year),
                });
                continue;
            };
            out.push(YearReturn {
                year: y.year,
                start_cents: start,
                end_cents: y.end_cents,
                added_cents: y.added_cents,
                gain_cents: y.end_cents - start - y.added_cents,
                return_rate: dietz(start, y.end_cents, y.added_cents),
                sp500_rate: market(y.year),
            });
        }
        let both: Vec<(f64, f64)> = out
            .iter()
            .filter_map(|y| Some((y.return_rate?, y.sp500_rate?)))
            .collect();
        let compound = |f: &dyn Fn(&(f64, f64)) -> f64| {
            (!both.is_empty()).then(|| both.iter().map(|p| 1.0 + f(p)).product::<f64>() - 1.0)
        };
        Ok(ReturnsReport {
            yours_total: compound(&|p| p.0),
            sp500_total: compound(&|p| p.1),
            years: out,
            data_through,
        })
    }
}
