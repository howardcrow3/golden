//! Estimated tax payments already made for a tax year (1040-ES and the state's own).
//!
//! The person types a payment in, or counts one found in their statements (a line paid to the
//! IRS or a state tax agency). A counted line is remembered by its id, so it can never be
//! counted twice, and it is filed under "Estimated tax", which Schedule C leaves out: income
//! tax is not a business cost. The quarterly estimate takes these payments off what is due.
use crate::App;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

pub const EST_PAYMENTS_KEY: &str = "estimated_payments";
/// The category a counted payment is filed under.
pub const EST_TAX_CATEGORY: &str = "Estimated tax";

/// Categories that hold income tax paid, which is never a business cost.
pub fn is_tax_payment_category(c: &str) -> bool {
    matches!(
        c.trim().to_lowercase().as_str(),
        "estimated tax"
            | "estimated taxes"
            | "income tax"
            | "income taxes"
            | "federal tax"
            | "federal taxes"
            | "federal income tax"
            | "state tax"
            | "state taxes"
            | "state income tax"
    )
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EstPayment {
    pub id: i64,
    /// The tax year the payment is for.
    pub year: i32,
    pub day: String,
    /// What was paid, as a positive amount.
    pub cents: i64,
    /// "federal" or "state".
    pub kind: String,
    /// The statement line it came from, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub txn_id: Option<i64>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FoundPayment {
    pub txn_id: i64,
    pub day: String,
    pub payee: String,
    pub cents: i64,
    pub kind: String,
}

/// "federal" or "state" for a payee that looks like a tax payment, else None.
pub fn payment_kind(payee: &str) -> Option<&'static str> {
    let p = payee.to_uppercase();
    let words: Vec<&str> = p
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let has = |w: &str| words.contains(&w);
    if p.contains("USATAXPYMT")
        || p.contains("1040ES")
        || p.contains("1040-ES")
        || has("EFTPS")
        || has("IRS")
        || (p.contains("TREAS") && p.contains("TAX"))
    {
        return Some("federal");
    }
    if p.contains("DEPT OF REV")
        || p.contains("DEPARTMENT OF REVENUE")
        || p.contains("FRANCHISE TAX")
        || p.contains("TAX COMM")
        || p.contains("STATE TAX")
        || p.contains("DEPT OF TAXATION")
        || p.contains("DEPARTMENT OF TAXATION")
        || p.contains("COMPTROLLER")
        || has("DOR")
    {
        return Some("state");
    }
    None
}

/// The last 1040-ES due date for `year`: January 15 of the next year, moved to the next
/// business day when it falls on a weekend or holiday.
fn last_due(year: i32) -> NaiveDate {
    crate::schedule_c::due_dates(year)[3]
}

/// The payment window for a tax year: from the day after the year before's last due date to
/// this year's last due date (a payment in early January is the last one for the year before).
fn window(year: i32) -> (NaiveDate, NaiveDate) {
    (
        last_due(year - 1) + chrono::Duration::days(1),
        last_due(year),
    )
}

fn kind_of(kind: &str) -> Result<&'static str, String> {
    match kind.trim().to_lowercase().as_str() {
        "federal" | "" => Ok("federal"),
        "state" => Ok("state"),
        other => Err(format!("A payment is federal or state, not {other}.")),
    }
}

impl App {
    fn all_est_payments(&self) -> Vec<EstPayment> {
        self.db
            .get_setting(EST_PAYMENTS_KEY)
            .ok()
            .flatten()
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default()
    }

    fn save_est_payments(&self, all: &[EstPayment]) -> Result<(), String> {
        let json = serde_json::to_string(all).map_err(|e| e.to_string())?;
        self.db
            .set_setting(EST_PAYMENTS_KEY, &json)
            .map_err(|e| e.to_string())
    }

    /// Payments made for `year`, oldest first.
    pub fn estimated_payments(&self, year: i32) -> Vec<EstPayment> {
        let mut v: Vec<EstPayment> = self
            .all_est_payments()
            .into_iter()
            .filter(|p| p.year == year)
            .collect();
        v.sort_by(|a, b| a.day.cmp(&b.day).then(a.id.cmp(&b.id)));
        v
    }

    /// Total (federal, state) paid for `year`.
    pub fn paid_for_year(&self, year: i32) -> (i64, i64) {
        self.estimated_payments(year)
            .iter()
            .fold((0, 0), |(f, s), p| match p.kind.as_str() {
                "state" => (f, s + p.cents),
                _ => (f + p.cents, s),
            })
    }

    /// Record a payment. With `txn_id`, the statement line is counted (once only) and filed
    /// under "Estimated tax" unless its month is closed.
    pub fn add_estimated_payment(
        &self,
        year: i32,
        day: &str,
        cents: i64,
        kind: &str,
        txn_id: Option<i64>,
    ) -> Result<EstPayment, String> {
        self.require_edit()?;
        let d = NaiveDate::parse_from_str(day.trim(), "%Y-%m-%d")
            .map_err(|_| "Enter the date as YYYY-MM-DD.".to_string())?;
        if cents <= 0 {
            return Err("Enter what was paid, more than zero.".into());
        }
        let kind = kind_of(kind)?;
        let mut all = self.all_est_payments();
        if let Some(t) = txn_id {
            if all.iter().any(|p| p.txn_id == Some(t)) {
                return Err("That payment is already counted.".into());
            }
            let txn = self.db.get_txn(t).map_err(|e| e.to_string())?;
            let filed = txn.category.as_deref().is_some_and(is_tax_payment_category);
            if !filed && !self.is_month_closed(txn.day)? {
                self.db
                    .set_txn_category(t, Some(EST_TAX_CATEGORY))
                    .map_err(|e| e.to_string())?;
            }
        }
        let p = EstPayment {
            id: all.iter().map(|p| p.id).max().unwrap_or(0) + 1,
            year,
            day: d.to_string(),
            cents,
            kind: kind.to_string(),
            txn_id,
        };
        all.push(p.clone());
        self.save_est_payments(&all)?;
        Ok(p)
    }

    pub fn remove_estimated_payment(&self, id: i64) -> Result<(), String> {
        self.require_edit()?;
        let mut all = self.all_est_payments();
        let before = all.len();
        all.retain(|p| p.id != id);
        if all.len() == before {
            return Err("That payment isn't recorded.".into());
        }
        self.save_est_payments(&all)
    }

    /// Statement lines in the year's payment window that look like tax payments and are not
    /// counted yet.
    pub fn found_estimated_payments(&self, year: i32) -> Result<Vec<FoundPayment>, String> {
        let counted: std::collections::HashSet<i64> = self
            .all_est_payments()
            .iter()
            .filter_map(|p| p.txn_id)
            .collect();
        let (from, to) = window(year);
        let mut out = vec![];
        for t in self.db.txns_between(from, to).map_err(|e| e.to_string())? {
            if t.amount.cents() >= 0
                || counted.contains(&t.id)
                || t.category.as_deref() == Some("Transfer")
            {
                continue;
            }
            let kind = payment_kind(&t.payee).or_else(|| {
                t.category
                    .as_deref()
                    .filter(|c| is_tax_payment_category(c))
                    .map(|c| {
                        if c.to_lowercase().contains("state") {
                            "state"
                        } else {
                            "federal"
                        }
                    })
            });
            let Some(kind) = kind else { continue };
            out.push(FoundPayment {
                txn_id: t.id,
                day: t.day.to_string(),
                payee: t.payee.clone(),
                cents: -t.amount.cents(),
                kind: kind.to_string(),
            });
        }
        Ok(out)
    }
}

/// The tax year a payment made on `day` most likely belongs to: up to the (moved) January due
/// date, the year before.
pub fn year_for(day: NaiveDate) -> i32 {
    if day <= last_due(day.year() - 1) {
        day.year() - 1
    } else {
        day.year()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tax_payees_are_told_apart() {
        assert_eq!(payment_kind("IRS USATAXPYMT 2706"), Some("federal"));
        assert_eq!(payment_kind("US TREASURY 1040ES"), Some("federal"));
        assert_eq!(payment_kind("EFTPS PAYMENT"), Some("federal"));
        assert_eq!(payment_kind("CA FRANCHISE TAX BD"), Some("state"));
        assert_eq!(payment_kind("NYS DEPT OF TAXATION"), Some("state"));
        assert_eq!(payment_kind("OR DOR PAYMENT"), Some("state"));
        // Not a tax: "first" contains "irs" but is not the word.
        assert_eq!(payment_kind("FIRST WATCH CAFE"), None);
        assert_eq!(payment_kind("DORITOS"), None);
    }

    #[test]
    fn early_january_belongs_to_the_year_before() {
        let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();
        assert_eq!(year_for(d(2027, 1, 14)), 2026);
        assert_eq!(year_for(d(2027, 1, 16)), 2027);
        assert_eq!(year_for(d(2026, 9, 15)), 2026);
    }

    #[test]
    fn a_due_date_moved_past_january_15_still_belongs_to_the_year_before() {
        let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();
        // The last 2027 payment is due January 18, 2028 (the 15th is a Saturday and the 17th
        // is Martin Luther King Jr. Day).
        assert_eq!(year_for(d(2028, 1, 17)), 2027);
        assert_eq!(year_for(d(2028, 1, 18)), 2027);
        assert_eq!(year_for(d(2028, 1, 19)), 2028);
        assert_eq!(window(2027), (d(2027, 1, 16), d(2028, 1, 18)));
        assert_eq!(window(2028), (d(2028, 1, 19), d(2029, 1, 16)));
    }

    #[test]
    fn tax_categories_are_known() {
        assert!(is_tax_payment_category("Estimated tax"));
        assert!(is_tax_payment_category(" state income tax "));
        assert!(!is_tax_payment_category("Taxes and licenses"));
        assert!(!is_tax_payment_category("Property tax"));
    }
}
