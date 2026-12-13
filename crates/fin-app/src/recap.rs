//! The Monday recap: last week in a few lines, and two or three saving moves found on this
//! computer.
//!
//! Every figure comes from data Golden already has: last week's spending against the week
//! before, regular payments due in the next seven days, this month's budget pace, and saving
//! moves found by fixed rules (fees, a price rise on a regular payment, high-rate debt next to
//! spare cash, employer match left on the table). Nothing leaves the computer. The optional
//! email notice (see `recap_notice`) says only that a recap is ready, never a figure.

use crate::App;
use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};

const SEEN_KEY: &str = "recap.seen";
const NOTICE_KEY: &str = "recap.notice";
/// Saving moves shown at most.
const MAX_MOVES: usize = 3;
/// Regular payments shown at most.
const MAX_BILLS: usize = 5;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Bill {
    pub payee: String,
    /// Typical amount, positive.
    pub cents: i64,
    pub day: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BudgetPace {
    pub spent_cents: i64,
    pub budget_cents: i64,
    /// How much of the month has gone, in percent.
    pub month_gone_pct: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavingMove {
    /// fees, price_rise, debt_vs_cash, employer_match
    pub kind: String,
    pub text: String,
    /// Roughly what it saves in a year.
    pub yearly_cents: i64,
    /// The page that holds the detail.
    pub page: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyRecap {
    /// Monday of the week the recap covers.
    pub week_of: String,
    pub spent_cents: i64,
    pub prior_week_cents: i64,
    pub bills: Vec<Bill>,
    pub budget: Option<BudgetPace>,
    pub moves: Vec<SavingMove>,
    /// Whether the person has closed this week's card.
    pub seen: bool,
}

/// The opt-in email notice: where to send "your recap is ready", and whether it is on.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RecapNotice {
    pub on: bool,
    pub email: String,
    /// Monday of the last week a notice went out for.
    #[serde(default)]
    pub last_sent: Option<String>,
    /// True once the person has clicked the link in the confirmation email.
    #[serde(default)]
    pub confirmed: bool,
}

fn monday_of(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

fn dollars(c: i64) -> String {
    fin_core::Money::from_cents(c.abs())
        .to_string()
        .trim_end_matches(".00")
        .to_string()
}

impl App {
    /// The recap of the last whole week (Monday to Sunday) before `today`.
    pub fn weekly_recap(&self) -> Result<WeeklyRecap, String> {
        let today = (self.clock)();
        let this_monday = monday_of(today);
        let week = this_monday - Duration::days(7);
        let spent = |from: NaiveDate| -> Result<i64, String> {
            Ok(self
                .cash_flow(from, from + Duration::days(6), "week")?
                .iter()
                .map(|r| r.spending_cents)
                .sum())
        };
        let spent_cents = spent(week)?;
        let prior_week_cents = spent(week - Duration::days(7))?;

        let mut bills: Vec<Bill> = self
            .recurring_all()?
            .into_iter()
            .filter(|r| r.typical_cents < 0)
            .filter_map(|r| {
                let d = NaiveDate::parse_from_str(&r.next_expected, "%Y-%m-%d").ok()?;
                (d >= today && d < today + Duration::days(7)).then(|| Bill {
                    payee: r.payee,
                    cents: -r.typical_cents,
                    day: r.next_expected,
                })
            })
            .collect();
        bills.sort_by(|a, b| a.day.cmp(&b.day));
        bills.truncate(MAX_BILLS);

        let day = today.format("%Y-%m-%d").to_string();
        let budget = self
            .budget_status(&day, "month")?
            .into_iter()
            .find(|r| r.category == "Total")
            .map(|r| {
                let days_in = days_in_month(today);
                BudgetPace {
                    spent_cents: r.spent_cents,
                    budget_cents: r.budget_cents,
                    month_gone_pct: today.day() as i64 * 100 / days_in,
                }
            });

        let seen = self
            .db
            .get_setting(SEEN_KEY)
            .map_err(|e| e.to_string())?
            .as_deref()
            == Some(week.format("%Y-%m-%d").to_string().as_str());
        Ok(WeeklyRecap {
            week_of: week.format("%Y-%m-%d").to_string(),
            spent_cents,
            prior_week_cents,
            bills,
            budget,
            moves: self.saving_moves()?,
            seen,
        })
    }

    /// Close this week's recap card.
    pub fn mark_recap_seen(&self, week_of: &str) -> Result<(), String> {
        crate::parse_day(week_of)?;
        self.db
            .set_setting(SEEN_KEY, week_of)
            .map_err(|e| e.to_string())
    }

    fn recurring_all(&self) -> Result<Vec<crate::recurring::Recurring>, String> {
        let today = (self.clock)();
        let from = (today - Duration::days(400)).format("%Y-%m-%d").to_string();
        self.recurring(&from, &today.format("%Y-%m-%d").to_string())
    }

    /// Up to three saving moves, biggest first.
    pub fn saving_moves(&self) -> Result<Vec<SavingMove>, String> {
        let today = (self.clock)();
        let mut out = vec![];

        // Fees in the last 90 days, as a yearly figure.
        let from = today - Duration::days(90);
        let fees: i64 = self
            .transactions(
                &from.format("%Y-%m-%d").to_string(),
                &today.format("%Y-%m-%d").to_string(),
                false,
            )?
            .into_iter()
            .filter(|t| t.amount_cents < 0 && t.category.as_deref() != Some("Transfer"))
            .filter(|t| {
                let w = format!("{} {}", t.payee, t.memo).to_lowercase();
                [
                    "overdraft",
                    "late fee",
                    "late charge",
                    "atm fee",
                    "service fee",
                    "maintenance fee",
                    "monthly fee",
                    "nsf",
                ]
                .iter()
                .any(|k| w.contains(k))
            })
            .map(|t| -t.amount_cents)
            .sum();
        if fees > 0 {
            out.push(SavingMove {
                kind: "fees".into(),
                text: format!(
                    "You paid {} in bank fees in the last 90 days. A fee-free account or overdraft alerts could stop them.",
                    dollars(fees)
                ),
                yearly_cents: fees * 365 / 90,
                page: "Transactions".into(),
            });
        }

        // A regular payment that costs more than it used to.
        let tx_from = (today - Duration::days(400)).format("%Y-%m-%d").to_string();
        let lines = self.transactions(&tx_from, &today.format("%Y-%m-%d").to_string(), false)?;
        for r in self.recurring_all()? {
            if r.typical_cents >= 0 || !matches!(r.cadence.as_str(), "monthly" | "yearly") {
                continue;
            }
            let mut amounts: Vec<(String, i64)> = lines
                .iter()
                .filter(|t| t.payee == r.payee && t.amount_cents < 0)
                .map(|t| (t.day.clone(), -t.amount_cents))
                .collect();
            amounts.sort();
            let (Some(first), Some(last)) = (amounts.first(), amounts.last()) else {
                continue;
            };
            let rise = last.1 - first.1;
            if amounts.len() >= 3 && rise * 10 >= first.1 && rise >= 100 {
                let per_year = if r.cadence == "monthly" { 12 } else { 1 };
                out.push(SavingMove {
                    kind: "price_rise".into(),
                    text: format!(
                        "{} went up from {} to {}. Worth checking for a cheaper plan or cancelling.",
                        r.payee,
                        dollars(first.1),
                        dollars(last.1)
                    ),
                    yearly_cents: rise * per_year,
                    page: "Transactions".into(),
                });
            }
        }

        // High-rate debt next to cash beyond a month of spending.
        let accounts = self.accounts()?;
        let cash: i64 = accounts
            .iter()
            .filter(|a| matches!(a.kind.as_str(), "checking" | "savings"))
            .map(|a| a.balance_cents.max(0))
            .sum();
        let month_spend = {
            let m = today - Duration::days(30);
            self.cash_flow(m, today, "month")?
                .iter()
                .map(|r| r.spending_cents)
                .sum::<i64>()
        };
        let spare = cash - month_spend;
        if spare > 0 {
            if let Some(d) = self
                .debt_plan(0)?
                .debts
                .into_iter()
                .filter(|d| d.has_terms && d.apr_bp >= 1_000 && d.balance_cents > 0)
                .max_by_key(|d| d.apr_bp)
            {
                let pay = spare.min(d.balance_cents);
                out.push(SavingMove {
                    kind: "debt_vs_cash".into(),
                    text: format!(
                        "{} charges {}% while {} sits in cash beyond a month of spending. Paying {} off saves interest.",
                        d.name,
                        d.apr_bp as f64 / 100.0,
                        dollars(spare),
                        dollars(pay)
                    ),
                    yearly_cents: pay * d.apr_bp / 10_000,
                    page: "Overview".into(),
                });
            }
        }

        // Employer match with nothing saved toward it.
        if let Ok(h) = self.household() {
            for s in h.streams.iter() {
                if s.employer_match_cents > 0 && s.contribution_cents == 0 {
                    out.push(SavingMove {
                        kind: "employer_match".into(),
                        text: format!(
                            "{} offers a {} a year match, but nothing goes into the 401(k). Saving enough to get the match is free money.",
                            s.label,
                            dollars(s.employer_match_cents)
                        ),
                        yearly_cents: s.employer_match_cents,
                        page: "Retirement".into(),
                    });
                }
            }
        }

        out.sort_by_key(|m| std::cmp::Reverse(m.yearly_cents));
        out.truncate(MAX_MOVES);
        Ok(out)
    }

    pub fn recap_notice(&self) -> Result<RecapNotice, String> {
        Ok(self
            .db
            .get_setting(NOTICE_KEY)
            .map_err(|e| e.to_string())?
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default())
    }

    /// Turn the Monday email notice on or off. It carries no figures, only that a recap is
    /// ready, and never goes out in Private mode.
    pub fn set_recap_notice(&self, on: bool, email: &str) -> Result<RecapNotice, String> {
        let email = email.trim();
        if on && (!email.contains('@') || email.len() > 200 || email.contains(char::is_whitespace))
        {
            return Err("Enter the email address for the Monday notice.".into());
        }
        let mut n = self.recap_notice()?;
        if !on || !n.email.eq_ignore_ascii_case(email) {
            n.confirmed = false;
        }
        n.on = on;
        n.email = email.to_string();
        let json = serde_json::to_string(&n).map_err(|e| e.to_string())?;
        self.db
            .set_setting(NOTICE_KEY, &json)
            .map_err(|e| e.to_string())?;
        Ok(n)
    }

    /// The address to send this week's notice to, if one is due: on, a Monday or later in the
    /// week, and not sent for this week yet. The shell sends it and then calls
    /// `recap_notice_sent`.
    pub fn recap_notice_due(&self) -> Result<Option<(String, String)>, String> {
        let n = self.recap_notice()?;
        let week = (monday_of((self.clock)()) - Duration::days(7))
            .format("%Y-%m-%d")
            .to_string();
        if !n.on || n.email.is_empty() || n.last_sent.as_deref() == Some(week.as_str()) {
            return Ok(None);
        }
        Ok(Some((n.email, week)))
    }

    /// The service says the address is confirmed.
    pub fn recap_notice_confirmed(&self) -> Result<(), String> {
        let mut n = self.recap_notice()?;
        n.confirmed = true;
        let json = serde_json::to_string(&n).map_err(|e| e.to_string())?;
        self.db
            .set_setting(NOTICE_KEY, &json)
            .map_err(|e| e.to_string())
    }

    pub fn recap_notice_sent(&self, week_of: &str) -> Result<(), String> {
        let mut n = self.recap_notice()?;
        n.last_sent = Some(week_of.to_string());
        n.confirmed = true;
        let json = serde_json::to_string(&n).map_err(|e| e.to_string())?;
        self.db
            .set_setting(NOTICE_KEY, &json)
            .map_err(|e| e.to_string())
    }
}

fn days_in_month(d: NaiveDate) -> i64 {
    let first = d.with_day(1).expect("day 1");
    let next = if d.month() == 12 {
        NaiveDate::from_ymd_opt(d.year() + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(d.year(), d.month() + 1, 1)
    }
    .expect("valid");
    (next - first).num_days()
}

#[cfg(test)]
mod tests {
    use super::{days_in_month, monday_of};
    use chrono::NaiveDate;

    #[test]
    fn weeks_start_on_monday() {
        let d = |y, m, dd| NaiveDate::from_ymd_opt(y, m, dd).unwrap();
        assert_eq!(monday_of(d(2026, 12, 13)), d(2026, 12, 7));
        assert_eq!(monday_of(d(2026, 12, 7)), d(2026, 12, 7));
        assert_eq!(days_in_month(d(2028, 2, 3)), 29);
    }
}
