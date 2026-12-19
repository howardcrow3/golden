//! A refund cancels the purchase it returns: counting the purchase as spending and the refund as
//! income would overstate both. After each import or bank sync, a refund that equals an earlier
//! purchase from the same shop in the same account is paired with it, and the pair is left out
//! of income and spending totals. Both stay in the list, and balances are unchanged.
use crate::transfers::CATEGORY as TRANSFER;
use crate::App;
use chrono::NaiveDate;
use fin_db::dupes::same_payee;
use fin_db::sides::SideBy;

/// How long after the purchase a refund may arrive.
const WINDOW_DAYS: i64 = 120;

impl App {
    /// Pair full refunds with their purchases. Returns how many transactions were newly marked.
    pub fn mark_refunds(&self) -> Result<usize, String> {
        let from = NaiveDate::from_ymd_opt(1900, 1, 1).unwrap();
        let to = NaiveDate::from_ymd_opt(2999, 12, 31).unwrap();
        let txns = self.db.txns_between(from, to).map_err(|e| e.to_string())?;
        let mut done: std::collections::HashSet<i64> = self
            .db
            .netted_ids()
            .map_err(|e| e.to_string())?
            .into_iter()
            .collect();
        // Money in that is filed as income (pay, interest, dividends) is never a refund.
        let mut income = self.rules.income_categories();
        income.extend(
            crate::categories::STARTER_INCOME
                .iter()
                .map(|s| s.to_string()),
        );
        income.extend(
            [
                "Income",
                "Salary",
                "Wages",
                "Interest",
                "Dividends",
                "Pension",
                "Social Security",
            ]
            .map(String::from),
        );
        let mut marked = vec![];
        for refund in txns.iter().filter(|t| t.amount.cents() > 0) {
            if done.contains(&refund.id)
                || refund.category.as_deref() == Some(TRANSFER)
                || refund
                    .category
                    .as_ref()
                    .is_some_and(|c| income.iter().any(|i| i.eq_ignore_ascii_case(c)))
            {
                continue;
            }
            // The nearest earlier purchase of exactly this amount from the same shop.
            let hit = txns
                .iter()
                .filter(|p| {
                    p.account == refund.account
                        && p.amount.cents() == -refund.amount.cents()
                        && !done.contains(&p.id)
                        && p.category.as_deref() != Some(TRANSFER)
                        && p.day <= refund.day
                        && (refund.day - p.day).num_days() <= WINDOW_DAYS
                        && !p.payee.trim().is_empty()
                        && same_payee(&p.payee, &refund.payee)
                })
                .max_by_key(|p| (p.day, p.id));
            if let Some(p) = hit {
                done.insert(p.id);
                done.insert(refund.id);
                marked.extend([p.id, refund.id]);
            }
        }
        self.db
            .set_netted(&marked, true)
            .map_err(|e| e.to_string())?;
        let mut count = marked.len();
        // Money back that is less than an earlier purchase from the same shop is part of it
        // returned: it lowers spending instead of counting as income. Several such refunds
        // never add up to more than the purchase.
        let already: std::collections::HashSet<i64> = self
            .db
            .refund_ids()
            .map_err(|e| e.to_string())?
            .into_iter()
            .collect();
        let hand_sides = self.db.txn_sides().map_err(|e| e.to_string())?;
        let side_by = self.db.txn_side_by().map_err(|e| e.to_string())?;
        let mut left: std::collections::HashMap<i64, i64> = Default::default();
        let mut refunds: Vec<&fin_db::ledger::Txn> = txns
            .iter()
            .filter(|t| t.amount.cents() > 0 && !done.contains(&t.id))
            .collect();
        refunds.sort_by_key(|t| (t.day, t.id));
        let mut partial = vec![];
        for refund in refunds {
            if refund.category.as_deref() == Some(TRANSFER)
                || refund
                    .category
                    .as_ref()
                    .is_some_and(|c| income.iter().any(|i| i.eq_ignore_ascii_case(c)))
            {
                continue;
            }
            let hit = txns
                .iter()
                .filter(|p| {
                    p.account == refund.account
                        && p.amount.cents() < 0
                        && !done.contains(&p.id)
                        && p.category.as_deref() != Some(TRANSFER)
                        && p.day <= refund.day
                        && (refund.day - p.day).num_days() <= WINDOW_DAYS
                        && !p.payee.trim().is_empty()
                        && same_payee(&p.payee, &refund.payee)
                        && *left.get(&p.id).unwrap_or(&-p.amount.cents()) >= refund.amount.cents()
                })
                .max_by_key(|p| (p.day, p.id));
            let Some(p) = hit else { continue };
            *left.entry(p.id).or_insert(-p.amount.cents()) -= refund.amount.cents();
            // Money back counts on the side of the purchase it returns, so a returned business
            // purchase lowers business spending, not personal spending. A refund put on a side
            // by hand stays there, and a closed month is left as it is.
            let closed = self.is_month_closed(refund.day)?;
            let by_hand = hand_sides.contains_key(&refund.id) && !side_by.contains_key(&refund.id);
            let side = hand_sides.get(&p.id).copied();
            if !by_hand && !closed && hand_sides.get(&refund.id).copied() != side {
                self.db
                    .set_txn_side_by(refund.id, side, SideBy::Refund)
                    .map_err(|e| e.to_string())?;
            }
            if !already.contains(&refund.id) {
                partial.push(refund.id);
                // File it with the purchase so the category's spending goes down.
                if refund.category.is_none() && !closed {
                    if let Some(c) = &p.category {
                        self.db
                            .set_txn_category(refund.id, Some(c))
                            .map_err(|e| e.to_string())?;
                    }
                }
            }
        }
        self.db
            .set_refund(&partial, true)
            .map_err(|e| e.to_string())?;
        count += partial.len();
        Ok(count)
    }
}
