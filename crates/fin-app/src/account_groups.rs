//! Account groups (ACC-09): your own names for sets of accounts, such as Kids, Rental or
//! Emergency. Each account sits in at most one group, so group totals never count a dollar twice.
//! The balance sheet shows a subtotal per group and Transactions can show one group's lines.
use crate::App;
use serde::Serialize;
use std::collections::BTreeMap;

const KEY: &str = "account_groups";
const MAX_GROUPS: usize = 20;
const MAX_NAME: usize = 40;

/// One group's share of the balance sheet.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GroupTotal {
    /// The group's name, or "Not in a group".
    pub name: String,
    pub assets_cents: i64,
    pub debts_cents: i64,
    pub net_cents: i64,
    pub accounts: Vec<String>,
}

pub const UNGROUPED: &str = "Not in a group";

impl App {
    /// Account id to group name.
    pub fn account_group_map(&self) -> Result<BTreeMap<i64, String>, String> {
        match self.db.get_setting(KEY).map_err(|e| e.to_string())? {
            Some(s) => {
                serde_json::from_str(&s).map_err(|e| format!("account groups are unreadable: {e}"))
            }
            None => Ok(BTreeMap::new()),
        }
    }

    /// The group names in use, sorted.
    pub fn account_group_names(&self) -> Result<Vec<String>, String> {
        let mut names: Vec<String> = self.account_group_map()?.into_values().collect();
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        Ok(names)
    }

    /// Put an account in a group, or take it out with `None` or an empty name. A name that
    /// matches an existing group in any case joins that group.
    pub fn set_account_group(&self, account_id: i64, group: Option<&str>) -> Result<(), String> {
        self.require_edit()?;
        if !self.accounts()?.iter().any(|a| a.id == account_id) {
            return Err("No such account.".into());
        }
        let mut map = self.account_group_map()?;
        let name = group.map(str::trim).filter(|g| !g.is_empty());
        match name {
            None => {
                map.remove(&account_id);
            }
            Some(g) => {
                if g.chars().count() > MAX_NAME {
                    return Err(format!("Keep a group name under {MAX_NAME} letters."));
                }
                if g.eq_ignore_ascii_case(UNGROUPED) {
                    return Err("Choose another name for the group.".into());
                }
                let existing = map.values().find(|n| n.eq_ignore_ascii_case(g)).cloned();
                let g = match existing {
                    Some(n) => n,
                    None => {
                        let mut others: Vec<&String> = map
                            .iter()
                            .filter(|(id, _)| **id != account_id)
                            .map(|(_, n)| n)
                            .collect();
                        others.sort();
                        others.dedup();
                        if others.len() >= MAX_GROUPS {
                            return Err(format!("You can have up to {MAX_GROUPS} groups."));
                        }
                        g.to_string()
                    }
                };
                map.insert(account_id, g);
            }
        }
        self.db
            .set_setting(
                KEY,
                &serde_json::to_string(&map).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())
    }

    /// Ids of the accounts in a group (case ignored).
    pub fn accounts_in_group(&self, group: &str) -> Result<Vec<i64>, String> {
        Ok(self
            .account_group_map()?
            .into_iter()
            .filter(|(_, n)| n.eq_ignore_ascii_case(group.trim()))
            .map(|(id, _)| id)
            .collect())
    }
}

/// Subtotals per group from balance sheet lines; empty when no account is in a group.
pub fn group_totals(lines: &[(Option<String>, String, i64, bool)]) -> Vec<GroupTotal> {
    if lines.iter().all(|(g, ..)| g.is_none()) {
        return vec![];
    }
    let mut by: BTreeMap<String, GroupTotal> = BTreeMap::new();
    for (group, name, cents, debt) in lines {
        let key = group.clone().unwrap_or_else(|| UNGROUPED.to_string());
        let t = by.entry(key.clone()).or_insert_with(|| GroupTotal {
            name: key,
            assets_cents: 0,
            debts_cents: 0,
            net_cents: 0,
            accounts: vec![],
        });
        if *debt {
            t.debts_cents += cents;
            t.net_cents -= cents;
        } else {
            t.assets_cents += cents;
            t.net_cents += cents;
        }
        t.accounts.push(name.clone());
    }
    let mut out: Vec<GroupTotal> = by.into_values().collect();
    // Named groups by size, the ungrouped rest last.
    out.sort_by(|a, b| {
        (a.name == UNGROUPED)
            .cmp(&(b.name == UNGROUPED))
            .then(b.net_cents.cmp(&a.net_cents))
            .then(a.name.cmp(&b.name))
    });
    out
}
