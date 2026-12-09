//! Needs and wants: split a year of real spending into what the household must pay (housing,
//! food, insurance, bills) and what it could cut (eating out, travel, shopping). The needs
//! total becomes the floor that guardrails and the 4% rule never cut below.
//!
//! Golden guesses from the category name; the person can flip any category and the choice is
//! kept. Spending comes from the same totals as everywhere else, so transfers, refunds, hidden
//! lines and split parts are counted once.
use crate::App;
use chrono::Datelike;
use fin_core::{Grain, PeriodKey};
use fin_db::ledger::Metric;
use serde::Serialize;
use std::collections::BTreeMap;

pub const NEEDS_KEY: &str = "spending.needs";
const LOOK_BACK: usize = 12;

/// Words in a category name that mark it as a need.
const NEED_WORDS: [&str; 25] = [
    "housing",
    "rent",
    "mortgage",
    "utilit",
    "electric",
    "water",
    "internet",
    "phone",
    "grocer",
    "insurance",
    "health",
    "medical",
    "doctor",
    "dental",
    "pharmac",
    "childcare",
    "child care",
    "daycare",
    "transport",
    "fuel",
    "gas",
    "loan",
    "debt",
    "property",
    "car payment",
];

/// Golden's guess: is a category with this name a need?
pub fn guess_need(category: &str) -> bool {
    let c = category.to_lowercase();
    NEED_WORDS.iter().any(|w| c.contains(w))
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NeedRow {
    pub category: String,
    /// Spending a year (the months counted, scaled to twelve).
    pub annual_cents: i64,
    pub need: bool,
    /// True when Golden guessed; false when the person chose.
    pub guessed: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NeedsWants {
    /// Whole months of history counted (up to 12).
    pub months: usize,
    pub needs_cents: i64,
    pub wants_cents: i64,
    /// Biggest first.
    pub rows: Vec<NeedRow>,
}

impl App {
    fn need_choices(&self) -> Result<BTreeMap<String, bool>, String> {
        let Some(json) = self.db.get_setting(NEEDS_KEY).map_err(|e| e.to_string())? else {
            return Ok(BTreeMap::new());
        };
        Ok(serde_json::from_str(&json).unwrap_or_default())
    }

    /// Mark a category as a need (true) or a want (false); None lets Golden guess again.
    pub fn set_category_need(&mut self, category: &str, need: Option<bool>) -> Result<(), String> {
        self.require_edit()?;
        let category = category.trim();
        if category.is_empty() {
            return Err("Choose a category.".into());
        }
        let mut m = self.need_choices()?;
        match need {
            Some(n) => m.insert(category.to_string(), n),
            None => m.remove(category),
        };
        let json = serde_json::to_string(&m).map_err(|e| e.to_string())?;
        self.db
            .set_setting(NEEDS_KEY, &json)
            .map_err(|e| e.to_string())
    }

    /// The last 12 whole months of spending (personal side when a business is on), split
    /// into needs and wants, per year.
    pub fn needs_wants(&self, day: &str) -> Result<NeedsWants, String> {
        let today = crate::parse_day(day)?;
        let (_, spend_side) = self.budget_scope_pub(Some("personal"))?;
        let choices = self.need_choices()?;
        let mut sums: BTreeMap<String, i64> = BTreeMap::new();
        let mut months = 0usize;
        if let Some(first_day) = self.db.first_txn_day().map_err(|e| e.to_string())? {
            let mut start = PeriodKey::containing(Grain::Month, first_day);
            if first_day.day() > 7 {
                start = start.next();
            }
            let mut p = PeriodKey::containing(Grain::Month, today).prev();
            while months < LOOK_BACK && p.start >= start.start {
                for (cat, m) in self
                    .db
                    .side_category_totals(p, Metric::Spending, spend_side)
                    .map_err(|e| e.to_string())?
                {
                    if cat != "Uncategorized" && m.cents() > 0 {
                        *sums.entry(cat).or_default() += m.cents();
                    }
                }
                months += 1;
                p = p.prev();
            }
        }
        let mut rows: Vec<NeedRow> = sums
            .into_iter()
            .map(|(category, sum)| {
                let (need, guessed) = match choices.get(&category) {
                    Some(n) => (*n, false),
                    None => (guess_need(&category), true),
                };
                NeedRow {
                    annual_cents: (sum * 12 + months as i64 / 2) / months.max(1) as i64,
                    category,
                    need,
                    guessed,
                }
            })
            .collect();
        rows.sort_by(|a, b| {
            b.annual_cents
                .cmp(&a.annual_cents)
                .then(a.category.cmp(&b.category))
        });
        Ok(NeedsWants {
            months,
            needs_cents: rows.iter().filter(|r| r.need).map(|r| r.annual_cents).sum(),
            wants_cents: rows
                .iter()
                .filter(|r| !r.need)
                .map(|r| r.annual_cents)
                .sum(),
            rows,
        })
    }
}
