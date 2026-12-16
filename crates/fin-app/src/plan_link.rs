//! Plan from the books: offer the plan the numbers the statements show.
//!
//! With "I have a business" on, the last 12 full months of Business profit (income less
//! spending on the Business side) can become the plan's self-employed income, and Personal
//! spending alone can become the plan's yearly spending. Taking Personal spending is what keeps
//! the plan from counting business costs twice: they are already taken out of the profit. With
//! the switch off, spending is the whole household's and no business income is offered.
//! Nothing changes until the person accepts an offer.
use crate::est_payments::is_tax_payment_category;
use crate::household::StreamRow;
use crate::App;
use chrono::{Datelike, Duration, NaiveDate};
use fin_core::{Grain, PeriodKey};
use fin_db::ledger::Metric;
use fin_db::sides::Side;
use serde::Serialize;

/// The plan's stream that holds business profit taken from the statements.
pub const BUSINESS_STREAM: &str = "Business";

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlanFromBooks {
    pub from: String,
    pub to: String,
    /// Months in the window with any lines; amounts below are stretched to 12 months.
    pub months_with_data: i64,
    /// Yearly spending from the statements (Personal only when business mode is on).
    pub spending_cents: Option<i64>,
    pub plan_spending_cents: i64,
    /// Yearly business profit from the statements; None when business mode is off.
    pub business_profit_cents: Option<i64>,
    /// What the plan has now as self-employed income, if any.
    pub plan_business_cents: Option<i64>,
    pub business: bool,
}

/// The 12 full months before the month `today` is in.
fn window(today: NaiveDate) -> (NaiveDate, NaiveDate) {
    let first = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).expect("valid date");
    let to = first - Duration::days(1);
    let from = NaiveDate::from_ymd_opt(first.year() - 1, first.month(), 1).expect("valid date");
    (from, to)
}

fn yearly(total: i64, months: i64) -> i64 {
    (total as i128 * 12 / months as i128) as i64
}

impl App {
    /// Business-side spending filed as income tax paid, month by month over `from..=to`.
    fn business_tax_paid(&self, from: NaiveDate, to: NaiveDate) -> Result<i64, String> {
        let mut total = 0;
        let mut day = from;
        while day <= to {
            let p = PeriodKey::containing(Grain::Month, day);
            total += self
                .db
                .side_category_totals(p, Metric::Spending, Some(Side::Business))
                .map_err(|e| e.to_string())?
                .into_iter()
                .filter(|(c, _)| is_tax_payment_category(c))
                .map(|(_, m)| m.cents())
                .sum::<i64>();
            day = day
                .checked_add_months(chrono::Months::new(1))
                .expect("valid date");
        }
        Ok(total)
    }

    pub fn plan_from_books(&self) -> Result<PlanFromBooks, String> {
        let (from, to) = window((self.clock)());
        let business = self.business_enabled();
        let h = self.household()?;
        let rows = |side: Option<&str>| self.side_cash_flow(from, to, "month", side);
        let all = rows(None)?;
        let months = all.iter().filter(|r| r.count > 0).count() as i64;
        let (spending, profit) = if months == 0 {
            (None, None)
        } else if business {
            let personal: i64 = rows(Some("personal"))?
                .iter()
                .map(|r| r.spending_cents)
                .sum();
            let biz = rows(Some("business"))?;
            // Income tax paid from the business is not a business cost (as on Schedule C).
            let tax = self.business_tax_paid(from, to)?;
            let profit: i64 = biz
                .iter()
                .map(|r| r.income_cents - r.spending_cents)
                .sum::<i64>()
                + tax;
            (Some(yearly(personal, months)), Some(yearly(profit, months)))
        } else {
            let s: i64 = all.iter().map(|r| r.spending_cents).sum();
            (Some(yearly(s, months)), None)
        };
        let se: Vec<i64> = h
            .streams
            .iter()
            .filter(|s| s.self_employed)
            .map(|s| s.annual_cents)
            .collect();
        Ok(PlanFromBooks {
            from: from.to_string(),
            to: to.to_string(),
            months_with_data: months,
            spending_cents: spending,
            plan_spending_cents: h.spending_cents,
            business_profit_cents: profit,
            plan_business_cents: (!se.is_empty()).then(|| se.iter().sum()),
            business,
        })
    }

    /// Set the plan's yearly spending to what the statements show.
    pub fn use_books_spending(&self) -> Result<i64, String> {
        let books = self.plan_from_books()?;
        let cents = books
            .spending_cents
            .ok_or("Import a statement first, so there is spending to use.")?;
        let mut h = self.household()?;
        h.spending_cents = cents.max(0);
        self.save_household(&h)?;
        Ok(h.spending_cents)
    }

    /// Put the statements' business profit in the plan as self-employed income. It updates the
    /// stream it added before (or the only self-employed stream), else adds one for the first
    /// person, so the plan never holds the business twice.
    pub fn use_books_business(&self) -> Result<i64, String> {
        let books = self.plan_from_books()?;
        if !books.business {
            return Err("Turn on \"I have a business\" in Settings first.".into());
        }
        let cents = books
            .business_profit_cents
            .ok_or("Import a statement first, so there is business profit to use.")?
            .max(0);
        let mut h = self.household()?;
        let se: Vec<usize> = (0..h.streams.len())
            .filter(|&i| h.streams[i].self_employed)
            .collect();
        let target = se
            .iter()
            .copied()
            .find(|&i| h.streams[i].label == BUSINESS_STREAM)
            .or(if se.len() == 1 { Some(se[0]) } else { None });
        match target {
            Some(i) => h.streams[i].annual_cents = cents,
            None if se.len() > 1 => return Err(
                "Your plan has more than one business income. Change the one this is in the plan."
                    .into(),
            ),
            None => h.streams.push(StreamRow {
                id: String::new(),
                label: BUSINESS_STREAM.into(),
                person: 0,
                annual_cents: cents,
                self_employed: true,
                start_year: None,
                end_year: None,
                contribution_cents: 0,
                kind: None,
                employer_match_cents: 0,
                hsa_cents: 0,
                ..Default::default()
            }),
        }
        self.save_household(&h)?;
        Ok(cents)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_is_the_twelve_full_months_before_this_one() {
        let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();
        assert_eq!(window(d(2026, 11, 28)), (d(2025, 11, 1), d(2026, 10, 31)));
        assert_eq!(window(d(2026, 1, 3)), (d(2025, 1, 1), d(2025, 12, 31)));
    }

    #[test]
    fn a_short_history_is_stretched_to_a_year() {
        assert_eq!(yearly(300_000, 3), 1_200_000);
        assert_eq!(yearly(-1_000, 12), -1_000);
    }
}
