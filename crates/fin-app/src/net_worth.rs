//! The Net worth screen's history: what you held and owed at the end of each week, month,
//! quarter or year, split by kind, with the money that came in and went out in that period.
//!
//! Balances are rebuilt the same way as the balance sheet (starting balance plus every line), so
//! the last period always matches today's balance sheet. Income and spending count each line
//! once, as cash flow does: transfers between your own accounts, matched pairs and hidden lines
//! count for nothing. The owner and side filters pick accounts by their owner and side, and
//! lines (or split parts) by theirs, so the filtered views always add up to the whole household.
use crate::balance::{is_debt_kind, HOLDING_KINDS};
use crate::business::side_filter;
use crate::interview::bucket_of;
use crate::owners::OwnerChoice;
use crate::App;
use chrono::NaiveDate;
use fin_core::grain::PeriodKey;
use fin_db::owners::Owner;
use fin_db::sides::Side;
use serde::Serialize;
use std::collections::HashMap;

/// What you hold, in the order the chart stacks them up from zero.
pub const ASSET_CLASSES: [&str; 6] = [
    "Cash",
    "Taxable investments",
    "Tax-deferred",
    "Tax-free",
    "Home and property",
    "Other assets",
];
/// What you owe, in the order the chart stacks them down from zero.
pub const DEBT_CLASSES: [&str; 3] = ["Credit cards", "Mortgage", "Loans and other debts"];

/// The most periods one request returns (five years of weeks).
pub const MAX_PERIODS: u32 = 260;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NetWorthPeriod {
    /// "2026-11", "2026-Q4", "2026-W47" or "2026".
    pub period: String,
    /// The day the balances are taken: the period's last day, or today for the current one.
    pub end: String,
    /// Held at the end, per `ASSET_CLASSES`.
    pub assets: Vec<i64>,
    /// Owed at the end, per `DEBT_CLASSES`, as positive amounts.
    pub debts: Vec<i64>,
    pub assets_cents: i64,
    pub debts_cents: i64,
    pub net_worth_cents: i64,
    /// Net worth now less net worth at the end of the period before.
    pub change_cents: i64,
    /// Money in and money out in the period (both positive), as cash flow counts them.
    pub income_cents: i64,
    pub spending_cents: i64,
}

/// One account's balance at the end of each period, for its row and sparkline.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountSeries {
    pub id: i64,
    pub name: String,
    /// "Credit card", "401(k)": the account's kind, or a holding's label.
    pub kind: String,
    /// Whether it is owed today, and its class index in `DEBT_CLASSES` or `ASSET_CLASSES`.
    pub owed: bool,
    pub class: usize,
    /// Signed balance at the end of each period (money owed is negative).
    pub values: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NetWorthSeries {
    pub grain: String,
    pub asset_classes: Vec<String>,
    pub debt_classes: Vec<String>,
    pub periods: Vec<NetWorthPeriod>,
    /// Every account in view, largest first.
    pub accounts: Vec<AccountSeries>,
    /// The first day with any data (a line), if there is one.
    pub first_day: Option<String>,
    /// Who the owner filter can pick: the household's people, then joint.
    pub owners: Vec<OwnerChoice>,
    /// Whether the business side is on, so the side filter means something.
    pub business: bool,
}

/// Where an account's balance goes: (owed?, class index).
fn class_of(kind: &str, name: &str, label: Option<&str>, balance: i64) -> (bool, usize) {
    let k = kind.to_ascii_lowercase();
    let n = name.to_ascii_lowercase();
    if is_debt_kind(kind) {
        if balance > 0 {
            // An overpaid card or loan is money held.
            return (false, 0);
        }
        let i = if k.contains("mortgage") || k.contains("heloc") || n.contains("mortgage") {
            1
        } else if k.contains("credit") || k.contains("card") {
            0
        } else {
            2
        };
        return (true, i);
    }
    if balance < 0 {
        // An overdrawn account is money owed to the bank.
        return (true, 2);
    }
    if k == "property" || label == Some("Property") {
        return (false, 4);
    }
    if k.contains("hsa") || n.contains("hsa") {
        return (false, 3);
    }
    match bucket_of(kind, name) {
        Some("cash") => (false, 0),
        Some("taxable") => (false, 1),
        Some("traditional") => (false, 2),
        Some("roth") => (false, 3),
        _ if crate::is_investment_kind(kind) => (false, 1),
        _ if label.is_some_and(|l| HOLDING_KINDS.contains(&l)) => (false, 5),
        _ if k == "other" => (false, 5),
        // Anything else bank-like (a statement of unknown type) is cash.
        _ => (false, 0),
    }
}

/// One counted line or split part: its day, amount, owner and side.
struct Flow {
    day: NaiveDate,
    cents: i64,
    owner: Owner,
    side: Side,
    spending: bool,
}

impl App {
    /// Net worth by kind with income and spending for the last `periods` periods of `grain`
    /// (week, month, quarter or year), oldest first; 0 means every period since the first line.
    /// `owner` is a person id or "joint" (None for everyone); `side` is "personal" or
    /// "business" (None or "all" for both, and ignored while the business side is off).
    pub fn net_worth_series(
        &self,
        grain: &str,
        periods: u32,
        owner: Option<&str>,
        side: Option<&str>,
    ) -> Result<NetWorthSeries, String> {
        let g = crate::grain_of(grain)?;
        if periods > MAX_PERIODS {
            return Err(format!("Choose at most {MAX_PERIODS} periods."));
        }
        let business = self.business_enabled();
        let side = if business { side_filter(side)? } else { None };
        let owner = match owner.map(str::trim) {
            None | Some("") | Some("all") => None,
            Some(o) => Some(Owner::parse(o).map_err(|e| e.to_string())?),
        };
        let who = self.owners()?;
        let today = (self.clock)();

        let all = self
            .db
            .txns_between(
                NaiveDate::from_ymd_opt(1900, 1, 1).expect("valid"),
                NaiveDate::from_ymd_opt(2200, 1, 1).expect("valid"),
            )
            .map_err(|e| e.to_string())?;
        let first_day = all.iter().map(|t| t.day).min();

        // The accounts in view, with their starting balance and every line's amount by day.
        let labels = self.db.account_institutions().map_err(|e| e.to_string())?;
        let accounts: Vec<_> = self
            .accounts()?
            .into_iter()
            .filter(|a| owner.as_ref().is_none_or(|o| &who.account(a.id) == o))
            .filter(|a| side.is_none_or(|s| a.side == s.as_str()))
            .collect();
        let mut by_account: HashMap<i64, Vec<(NaiveDate, i64)>> = HashMap::new();
        for t in &all {
            by_account
                .entry(t.account.0)
                .or_default()
                .push((t.day, t.amount.cents()));
        }

        let flows = self.counted_flows(&all, &who)?;
        let flows: Vec<&Flow> = flows
            .iter()
            .filter(|f| owner.as_ref().is_none_or(|o| &f.owner == o))
            .filter(|f| side.is_none_or(|s| f.side == s))
            .collect();

        let last = PeriodKey::containing(g, today);
        let count = if periods == 0 {
            let start = PeriodKey::containing(g, first_day.unwrap_or(today).min(today));
            let n = PeriodKey::range(g, start.start, today).len() as u32;
            n.clamp(2, MAX_PERIODS)
        } else {
            periods
        };
        let mut keys = vec![last];
        while keys.len() < count as usize + 1 {
            let p = keys.last().expect("one").prev();
            keys.push(p);
        }
        keys.reverse();

        let mut rows: Vec<AccountSeries> = accounts
            .iter()
            .map(|a| AccountSeries {
                id: a.id,
                name: a.name.clone(),
                kind: labels
                    .get(&a.id)
                    .filter(|l| HOLDING_KINDS.contains(&l.as_str()))
                    .cloned()
                    .unwrap_or_else(|| a.kind.clone()),
                owed: false,
                class: 0,
                values: vec![],
            })
            .collect();
        let mut balances_at = |end: NaiveDate| -> (Vec<i64>, Vec<i64>) {
            let mut assets = vec![0; ASSET_CLASSES.len()];
            let mut debts = vec![0; DEBT_CLASSES.len()];
            for (a, row) in accounts.iter().zip(rows.iter_mut()) {
                let bal = a.opening_cents
                    + by_account
                        .get(&a.id)
                        .map(|v| v.iter().filter(|(d, _)| *d <= end).map(|(_, c)| c).sum())
                        .unwrap_or(0i64);
                let (owed, i) =
                    class_of(&a.kind, &a.name, labels.get(&a.id).map(String::as_str), bal);
                if owed {
                    debts[i] += -bal;
                } else {
                    assets[i] += bal;
                }
                row.values.push(bal);
                (row.owed, row.class) = (owed, i);
            }
            (assets, debts)
        };

        let mut out = vec![];
        let mut prev_net = None;
        for k in keys {
            let end = k.end().min(today);
            let (assets, debts) = balances_at(end);
            let assets_cents: i64 = assets.iter().sum();
            let debts_cents: i64 = debts.iter().sum();
            let net = assets_cents - debts_cents;
            let Some(before) = prev_net.replace(net) else {
                continue;
            };
            let (mut income, mut spending) = (0, 0);
            for f in flows.iter().filter(|f| f.day >= k.start && f.day <= end) {
                if f.spending {
                    spending -= f.cents;
                } else {
                    income += f.cents;
                }
            }
            out.push(NetWorthPeriod {
                period: k.to_string(),
                end: end.format("%Y-%m-%d").to_string(),
                assets,
                debts,
                assets_cents,
                debts_cents,
                net_worth_cents: net,
                change_cents: net - before,
                income_cents: income,
                spending_cents: spending,
            });
        }
        // The extra period before the first was only for its change.
        for r in &mut rows {
            r.values.remove(0);
        }
        rows.sort_by(|a, b| {
            let v = |r: &AccountSeries| r.values.last().copied().unwrap_or(0).abs();
            v(b).cmp(&v(a)).then(a.name.cmp(&b.name))
        });
        Ok(NetWorthSeries {
            grain: grain.to_string(),
            asset_classes: ASSET_CLASSES.iter().map(|s| s.to_string()).collect(),
            debt_classes: DEBT_CLASSES.iter().map(|s| s.to_string()).collect(),
            periods: out,
            accounts: rows,
            first_day: first_day.map(|d| d.format("%Y-%m-%d").to_string()),
            owners: self.owner_choices()?,
            business,
        })
    }

    /// Every line and split part that cash flow counts, with its owner and side.
    fn counted_flows(
        &self,
        txns: &[fin_db::ledger::Txn],
        who: &crate::owners::Owners,
    ) -> Result<Vec<Flow>, String> {
        let account_sides = self.db.account_sides().map_err(|e| e.to_string())?;
        let hand_sides = self.db.txn_sides().map_err(|e| e.to_string())?;
        let splits = self.db.all_sided_splits().map_err(|e| e.to_string())?;
        let flags = self.db.txn_flags().map_err(|e| e.to_string())?;
        let hidden = self.db.hidden_ids().map_err(|e| e.to_string())?;
        let mut out = vec![];
        for t in txns {
            let (netted, refund) = flags.get(&t.id).copied().unwrap_or((false, false));
            if netted || hidden.contains(&t.id) {
                continue;
            }
            let acct = t.account.0;
            let line_side = hand_sides
                .get(&t.id)
                .or_else(|| account_sides.get(&acct))
                .copied()
                .unwrap_or(Side::Personal);
            match splits.get(&t.id) {
                Some(parts) if !parts.is_empty() => {
                    for (i, (category, cents, side)) in parts.iter().enumerate() {
                        if category == "Transfer" {
                            continue;
                        }
                        out.push(Flow {
                            day: t.day,
                            cents: *cents,
                            owner: who.part(t.id, acct, i),
                            side: side.unwrap_or(line_side),
                            spending: *cents < 0 || refund,
                        });
                    }
                }
                _ => {
                    if t.category.as_deref() == Some("Transfer") {
                        continue;
                    }
                    let cents = t.amount.cents();
                    out.push(Flow {
                        day: t.day,
                        cents,
                        owner: who.line(t.id, acct),
                        side: line_side,
                        spending: cents < 0 || refund,
                    });
                }
            }
        }
        Ok(out)
    }

    /// As `net_worth_series`, for the Tauri layer and the assistant.
    pub fn net_worth_series_str(
        &self,
        grain: &str,
        periods: u32,
        owner: Option<String>,
        side: Option<String>,
    ) -> Result<NetWorthSeries, String> {
        self.net_worth_series(grain, periods, owner.as_deref(), side.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::class_of;

    #[test]
    fn accounts_land_in_the_right_class() {
        assert_eq!(class_of("checking", "Chase", None, 100), (false, 0));
        assert_eq!(class_of("investment", "Fidelity", None, 100), (false, 1));
        assert_eq!(class_of("retirement", "Work 401(k)", None, 100), (false, 2));
        assert_eq!(class_of("retirement", "Roth IRA", None, 100), (false, 3));
        assert_eq!(class_of("retirement", "Health HSA", None, 100), (false, 3));
        assert_eq!(
            class_of("property", "Home", Some("Property"), 100),
            (false, 4)
        );
        assert_eq!(class_of("other", "Civic", Some("Vehicle"), 100), (false, 5));
        assert_eq!(class_of("credit", "Visa", None, -100), (true, 0));
        assert_eq!(class_of("loan", "Home mortgage", None, -100), (true, 1));
        assert_eq!(class_of("loan", "Car loan", None, -100), (true, 2));
        // Overpaid card is held; overdrawn checking is owed.
        assert_eq!(class_of("credit", "Visa", None, 100), (false, 0));
        assert_eq!(class_of("checking", "Chase", None, -100), (true, 2));
    }
}
