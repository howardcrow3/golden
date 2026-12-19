//! The optional personal and business split. Off until the person turns on "I have a
//! business"; with it off every screen works exactly as before.
use crate::{grain_of, parse_day, App, CategoryRow, PeriodRow};
use chrono::NaiveDate;
use fin_core::PeriodKey;
use fin_db::ledger::{AccountId, Metric};
use fin_db::sides::{Side, SideBy};
use fin_ledger::normalize::{merchant_key, merchant_stem};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Setting key for the "I have a business" switch.
pub const BUSINESS_KEY: &str = "business_enabled";
/// Setting key for merchants remembered on a side: `{merchant stem: "business" | "personal"}`.
pub const SIDE_RULES_KEY: &str = "side_rules";
const MAX_SUGGESTIONS: usize = 200;

/// The parent Golden files its business cost categories under.
pub const BUSINESS_PARENT: &str = "Business expenses";
/// The income category for money the business earns.
pub const BUSINESS_INCOME: &str = "Business income";

/// Starter business categories, one or more per Schedule C line, offered while "I have a
/// business" is on. Each name lands on its Schedule C line by `schedule_c::default_line`.
pub const BUSINESS_STARTERS: [(&str, &str); 17] = [
    ("Advertising", BUSINESS_PARENT),
    ("Business vehicle", BUSINESS_PARENT),
    ("Fees and commissions", BUSINESS_PARENT),
    ("Contract labor", BUSINESS_PARENT),
    ("Business insurance", BUSINESS_PARENT),
    ("Legal and professional", BUSINESS_PARENT),
    ("Office expense", BUSINESS_PARENT),
    ("Software", BUSINESS_PARENT),
    ("Business rent", BUSINESS_PARENT),
    ("Repairs and maintenance", BUSINESS_PARENT),
    ("Supplies", BUSINESS_PARENT),
    ("Taxes and licenses", BUSINESS_PARENT),
    ("Business travel", BUSINESS_PARENT),
    ("Business meals", BUSINESS_PARENT),
    ("Business phone and internet", BUSINESS_PARENT),
    ("Wages", BUSINESS_PARENT),
    ("Other business expense", BUSINESS_PARENT),
];

/// Categories that are usually business costs (Schedule C style).
const BUSINESS_CATEGORIES: [&str; 12] = [
    "software",
    "advertising",
    "office supplies",
    "contractors",
    "contract labor",
    "business income",
    "business meals",
    "business travel",
    "legal and professional",
    "postage and shipping",
    "web hosting",
    "merchant fees",
];

pub fn is_business_category(c: &str) -> bool {
    let c = c.trim().to_lowercase();
    BUSINESS_CATEGORIES.contains(&c.as_str())
}

/// A line that may be business, waiting for a yes or no.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SideSuggestion {
    pub id: i64,
    pub day: String,
    pub payee: String,
    pub amount_cents: i64,
    pub account: String,
    pub reason: String,
}

/// A line's merchant key is the remembered stem, or starts with it as whole words: "zoom.us"
/// covers "zoom.us ca".
pub(crate) fn same_merchant(key: &str, stem: &str) -> bool {
    !stem.is_empty()
        && (key == stem
            || key
                .strip_prefix(stem)
                .is_some_and(|rest| rest.starts_with(' ')))
}

/// The side remembered for a payee: the longest remembered stem it matches.
fn rule_for<'a>(rules: &'a BTreeMap<String, String>, payee: &str) -> Option<&'a String> {
    let key = merchant_key(payee);
    rules
        .iter()
        .filter(|(stem, _)| same_merchant(&key, stem))
        .max_by_key(|(stem, _)| stem.len())
        .map(|(_, side)| side)
}

pub(crate) fn far_past() -> NaiveDate {
    NaiveDate::from_ymd_opt(1900, 1, 1).expect("valid date")
}
pub(crate) fn far_future() -> NaiveDate {
    NaiveDate::from_ymd_opt(2200, 1, 1).expect("valid date")
}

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
        // Lines that follow the account would change side, so none may be in a closed month.
        let own = self.db.txn_sides().map_err(|e| e.to_string())?;
        self.ensure_account_open(account_id, |id| own.contains_key(&id))?;
        self.db
            .set_account_side(AccountId(account_id), side)
            .map_err(|_| "No such account.".to_string())?;
        // A remembered merchant's lines are only moved where their account's side differs.
        self.apply_side_rules()?;
        self.mark_refunds().map(|_| ())
    }

    /// Put one line on a side by hand; an empty side makes it follow its account again.
    /// Whether filing a line under `category` puts it on the Business side: a business
    /// category, or any subcategory of "Business expenses". Only while the switch is on.
    pub fn files_to_business(&self, category: &str) -> bool {
        if !self.business_enabled() {
            return false;
        }
        let c = category.trim();
        c.eq_ignore_ascii_case(BUSINESS_PARENT)
            || c.eq_ignore_ascii_case(BUSINESS_INCOME)
            || is_business_category(c)
            || BUSINESS_STARTERS
                .iter()
                .any(|(n, _)| n.eq_ignore_ascii_case(c))
            || self
                .category_parents()
                .get(c)
                .is_some_and(|p| p.eq_ignore_ascii_case(BUSINESS_PARENT))
    }

    /// After a line is filed under a business category, put it on the Business side by hand
    /// unless it is there already. Returns whether it moved.
    pub(crate) fn follow_business_category(
        &self,
        txn_id: i64,
        category: &str,
    ) -> Result<bool, String> {
        if !self.files_to_business(category) {
            return Ok(false);
        }
        let sides = self.db.txn_side(txn_id).map_err(|e| e.to_string())?;
        if sides == Side::Business {
            return Ok(false);
        }
        self.db
            .set_txn_side(txn_id, Some(Side::Business))
            .map_err(|_| "No such transaction.".to_string())?;
        Ok(true)
    }

    pub fn set_txn_side(&self, txn_id: i64, side: &str) -> Result<(), String> {
        self.move_txn_side(txn_id, side, false).map(|_| ())
    }

    /// As `set_txn_side`; with `remember`, the merchant goes on that side from now on, and
    /// its other lines that have no side of their own (in open months) move too. Returns how
    /// many other lines moved.
    pub fn move_txn_side(&self, txn_id: i64, side: &str, remember: bool) -> Result<usize, String> {
        self.require_edit()?;
        let side = side_filter(Some(side))?;
        let txn = self
            .db
            .get_txn(txn_id)
            .map_err(|_| "No such transaction.".to_string())?;
        self.ensure_open(txn.day)?;
        self.db
            .set_txn_side(txn_id, side)
            .map_err(|_| "No such transaction.".to_string())?;
        let mut also = 0;
        if remember {
            let stem = merchant_stem(&txn.payee);
            if !stem.is_empty() {
                let mut rules = self.side_rules();
                match side {
                    Some(s) => rules.insert(stem, s.as_str().to_string()),
                    None => rules.remove(&stem),
                };
                self.save_side_rules(&rules)?;
                also = self.apply_side_rules()?;
            }
        }
        // A partial refund follows the purchase it returns.
        self.mark_refunds()?;
        Ok(also)
    }

    /// Merchants the person put on a side "from now on", by merchant stem.
    pub fn side_rules(&self) -> BTreeMap<String, String> {
        self.db
            .get_setting(SIDE_RULES_KEY)
            .ok()
            .flatten()
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default()
    }

    fn save_side_rules(&self, rules: &BTreeMap<String, String>) -> Result<(), String> {
        let json = serde_json::to_string(rules).map_err(|e| e.to_string())?;
        self.db
            .set_setting(SIDE_RULES_KEY, &json)
            .map_err(|e| e.to_string())
    }

    /// Put lines with no side of their own on the side their merchant was remembered for,
    /// where that differs from their account's. A line the rule moved earlier moves again when
    /// the rule changes or is forgotten. A line moved by hand (or following a purchase it
    /// refunds), and a line in a closed month, is left alone. Returns how many lines moved.
    pub(crate) fn apply_side_rules(&self) -> Result<usize, String> {
        let rules = self.side_rules();
        let own = self.db.txn_sides().map_err(|e| e.to_string())?;
        let by = self.db.txn_side_by().map_err(|e| e.to_string())?;
        let by_rule = |id: i64| by.get(&id) == Some(&SideBy::Rule);
        if rules.is_empty() && !own.keys().any(|id| by_rule(*id)) {
            return Ok(0);
        }
        let accounts = self.db.account_sides().map_err(|e| e.to_string())?;
        let all = self
            .db
            .txns_between(far_past(), far_future())
            .map_err(|e| e.to_string())?;
        let mut moved = 0;
        for t in all
            .iter()
            .filter(|t| !own.contains_key(&t.id) || by_rule(t.id))
        {
            let has = accounts
                .get(&t.account.0)
                .copied()
                .unwrap_or(Side::Personal);
            let want = rule_for(&rules, &t.payee)
                .and_then(|s| Side::parse(s).ok())
                .filter(|w| *w != has);
            if want == own.get(&t.id).copied() || self.is_month_closed(t.day)? {
                continue;
            }
            self.db
                .set_txn_side_by(t.id, want, SideBy::Rule)
                .map_err(|e| e.to_string())?;
            moved += 1;
        }
        Ok(moved)
    }

    /// Lines that look like business spending or income but count as Personal: a merchant
    /// filed as Business before, or a business-type category. Each waits for a yes (Business)
    /// or no (Personal); until then it counts as Personal. Empty with the switch off.
    pub fn side_suggestions(&self) -> Result<Vec<SideSuggestion>, String> {
        if !self.business_enabled() {
            return Ok(vec![]);
        }
        let accounts = self.db.account_sides().map_err(|e| e.to_string())?;
        let hand = self.db.txn_sides().map_err(|e| e.to_string())?;
        let netted: HashSet<i64> = self
            .db
            .netted_ids()
            .map_err(|e| e.to_string())?
            .into_iter()
            .collect();
        let names: HashMap<i64, String> = self
            .db
            .accounts()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(id, n, _, _)| (id.0, n))
            .collect();
        let all = self
            .db
            .txns_between(far_past(), far_future())
            .map_err(|e| e.to_string())?;
        let side_of = |t: &fin_db::ledger::Txn| {
            hand.get(&t.id)
                .or_else(|| accounts.get(&t.account.0))
                .copied()
                .unwrap_or(Side::Personal)
        };
        let business_merchants: HashSet<String> = all
            .iter()
            .filter(|t| side_of(t) == Side::Business)
            .map(|t| merchant_stem(&t.payee))
            .filter(|s| !s.is_empty())
            .collect();
        let mut out: Vec<SideSuggestion> = all
            .iter()
            .filter(|t| {
                !hand.contains_key(&t.id)
                    && side_of(t) == Side::Personal
                    && !netted.contains(&t.id)
                    && t.category.as_deref() != Some("Transfer")
            })
            .filter_map(|t| {
                let key = merchant_key(&t.payee);
                let reason = if business_merchants.iter().any(|m| same_merchant(&key, m)) {
                    "You filed this merchant as Business before.".to_string()
                } else {
                    let c = t.category.as_deref().filter(|c| is_business_category(c))?;
                    format!("{c} is usually a business cost.")
                };
                Some(SideSuggestion {
                    id: t.id,
                    day: t.day.format("%Y-%m-%d").to_string(),
                    payee: t.payee.clone(),
                    amount_cents: t.amount.cents(),
                    account: names.get(&t.account.0).cloned().unwrap_or_default(),
                    reason,
                })
            })
            .collect();
        out.sort_by(|a, b| b.day.cmp(&a.day).then(b.id.cmp(&a.id)));
        out.truncate(MAX_SUGGESTIONS);
        Ok(out)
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
