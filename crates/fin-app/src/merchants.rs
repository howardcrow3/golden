//! Look-alike merchants (TXN-11): names that are the same shop written differently ("AMZN Mktp"
//! and "Amazon.com") are suggested for merging. Merging saves a smart rule per old name that
//! shows it under the kept name, and runs it on existing lines, so future imports and bank
//! syncs follow too. Categories and budgets are untouched: only the name shown changes.
use crate::smart_rules::{Actions, Conditions, MerchantCondition, SmartRule, TextMatch};
use crate::App;
use fin_ledger::normalize::merchant_key;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

const DISMISSED_KEY: &str = "merchants.dismissed";

/// Short or brand forms banks use, and the brand they mean.
const ALIASES: &[(&str, &str)] = &[
    ("amzn", "amazon"),
    ("amazoncom", "amazon"),
    ("wm", "walmart"),
    ("wal-mart", "walmart"),
    ("wmt", "walmart"),
    ("sbux", "starbucks"),
    ("mcdonald's", "mcdonalds"),
    ("trader", "traderjoes"),
    ("tj", "traderjoes"),
    ("costco", "costco"),
    ("uber", "uber"),
    ("lyft", "lyft"),
];

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MerchantName {
    pub name: String,
    pub lines: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LookalikeGroup {
    /// Stable id for dismissing the suggestion.
    pub key: String,
    pub names: Vec<MerchantName>,
    /// The name with the most lines.
    pub suggested: String,
}

/// The word that identifies the shop: the first word of its key, without ".com" or "'s",
/// through the alias list.
fn brand(name: &str) -> Option<String> {
    let key = merchant_key(name);
    let first = key.split(' ').next()?.to_string();
    let mut w = first
        .trim_end_matches(".com")
        .trim_end_matches("'s")
        .replace(['.', '\''], "");
    if let Some((_, to)) = ALIASES
        .iter()
        .find(|(from, _)| *from == w || *from == first)
    {
        w = (*to).to_string();
    }
    (w.chars().filter(|c| c.is_alphabetic()).count() >= 3).then_some(w)
}

impl App {
    fn dismissed_merchant_groups(&self) -> Result<HashSet<String>, String> {
        Ok(self
            .db
            .get_setting(DISMISSED_KEY)
            .map_err(|e| e.to_string())?
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default())
    }

    /// Lines per name shown (merchant name if set, else the bank text).
    fn names_shown(&self) -> Result<Vec<(i64, String, String)>, String> {
        let from = crate::business::far_past().format("%Y-%m-%d").to_string();
        let to = crate::business::far_future().format("%Y-%m-%d").to_string();
        let rows = self.all_transactions(&from, &to)?;
        Ok(rows
            .into_iter()
            .map(|r| {
                (
                    r.id,
                    r.merchant.clone().unwrap_or_else(|| r.payee.clone()),
                    r.payee,
                )
            })
            .collect())
    }

    /// Groups of names that look like the same merchant, biggest first.
    pub fn merchant_lookalikes(&self) -> Result<Vec<LookalikeGroup>, String> {
        let dismissed = self.dismissed_merchant_groups()?;
        let mut counts: HashMap<String, usize> = HashMap::new();
        for (_, shown, _) in self.names_shown()? {
            *counts.entry(shown.trim().to_string()).or_default() += 1;
        }
        let mut by_brand: BTreeMap<String, Vec<MerchantName>> = BTreeMap::new();
        for (name, lines) in counts {
            if name.is_empty() {
                continue;
            }
            if let Some(b) = brand(&name) {
                by_brand
                    .entry(b)
                    .or_default()
                    .push(MerchantName { name, lines });
            }
        }
        let mut out: Vec<LookalikeGroup> = by_brand
            .into_iter()
            .filter(|(_, names)| names.len() >= 2)
            .map(|(b, mut names)| {
                names.sort_by(|a, b| b.lines.cmp(&a.lines).then(a.name.cmp(&b.name)));
                let mut ids: Vec<&str> = names.iter().map(|n| n.name.as_str()).collect();
                ids.sort();
                LookalikeGroup {
                    key: format!("{b}|{}", ids.join("|")),
                    suggested: names[0].name.clone(),
                    names,
                }
            })
            .filter(|g| !dismissed.contains(&g.key))
            .collect();
        out.sort_by_key(|g| std::cmp::Reverse(g.names.iter().map(|n| n.lines).sum::<usize>()));
        Ok(out)
    }

    /// Stop suggesting this group.
    pub fn dismiss_lookalike(&self, key: &str) -> Result<(), String> {
        let mut d = self.dismissed_merchant_groups()?;
        d.insert(key.to_string());
        let json = serde_json::to_string(&d).map_err(|e| e.to_string())?;
        self.db
            .set_setting(DISMISSED_KEY, &json)
            .map_err(|e| e.to_string())
    }

    /// Show every line under one of `names` as `into`, now and on future imports. Returns how
    /// many lines changed.
    pub fn merge_merchants(&mut self, names: &[String], into: &str) -> Result<usize, String> {
        self.require_edit()?;
        let into = into.trim();
        if into.is_empty() {
            return Err("Choose the name to keep.".into());
        }
        let wanted: HashSet<&str> = names
            .iter()
            .map(|n| n.trim())
            .filter(|n| *n != into)
            .collect();
        if wanted.is_empty() {
            return Err("Choose at least one other name to merge.".into());
        }
        // One rule per distinct bank text behind the merged names (keys cover digit variants).
        let mut payees: BTreeMap<String, String> = BTreeMap::new();
        for (_, shown, payee) in self.names_shown()? {
            if wanted.contains(shown.trim()) {
                payees.entry(merchant_key(&payee)).or_insert(payee);
            }
        }
        let mut changed = 0;
        for payee in payees.values() {
            let row = self.save_smart_rule(SmartRule {
                id: 0,
                name: format!("Merge into {into}"),
                enabled: true,
                when: Conditions {
                    merchant: Some(MerchantCondition {
                        how: TextMatch::Exact,
                        text: payee.clone(),
                    }),
                    ..Default::default()
                },
                then: Actions {
                    rename: Some(into.to_string()),
                    ..Default::default()
                },
            })?;
            changed += self.apply_smart_rule(row.rule.id)?;
        }
        Ok(changed)
    }
}
