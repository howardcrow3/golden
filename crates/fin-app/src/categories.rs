//! The category editor: add, rename, merge, hide and group categories.
//!
//! Golden keeps category names in a few places besides the ledger: budgets, budget groups,
//! needs and wants, Schedule C lines, split rules and smart rules. Renaming or merging updates
//! all of them so nothing is left pointing at a name that no longer exists. The built-in
//! merchant rules follow too (through saved aliases), so new imports land in the new name.
//! The person's own remembered rules follow on a rename, and on a merge only when they say so.

use crate::App;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

const HIDDEN_KEY: &str = "categories.hidden";
const GROUPS_KEY: &str = "categories.groups";
const ALIASES_KEY: &str = "categories.aliases";
const RULES_KEY: &str = "user_rules";

/// Settings whose keys or `category` fields hold category names.
const NAMED_SETTINGS: [&str; 7] = [
    crate::budget::KEY,
    crate::budget::BUSINESS_KEY,
    crate::budget_groups::KINDS_KEY,
    crate::needs_wants::NEEDS_KEY,
    crate::schedule_c::SCHEDULE_C_MAP_KEY,
    crate::split_rules::SPLIT_RULES_KEY,
    crate::smart_rules::SMART_RULES_KEY,
];

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CategoryRow {
    pub name: String,
    /// income, expense or transfer.
    pub kind: String,
    /// Transactions and split parts filed here.
    pub lines: i64,
    pub hidden: bool,
    /// The group it is shown under, if any.
    pub group: Option<String>,
    /// Golden's own (Transfer): it can't be renamed, merged or hidden.
    pub locked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MergeResult {
    /// Lines moved into the kept category.
    pub moved: i64,
    /// The person's remembered rules that now file into the kept category.
    pub rules_rewritten: usize,
}

/// Rename `old` to `new` inside a setting's JSON: object keys (combining amounts when both
/// exist, otherwise keeping the existing entry), `category` string fields, and plain strings
/// in lists (deduplicated).
fn rename_in(v: &mut Value, old: &str, new: &str) {
    match v {
        Value::Object(m) => {
            if let Some(moved) = m.remove(old) {
                match m.get_mut(new) {
                    Some(existing) => {
                        if let (Some(a), Some(b)) = (existing.as_i64(), moved.as_i64()) {
                            *existing = Value::from(a + b);
                        }
                    }
                    None => {
                        m.insert(new.to_string(), moved);
                    }
                }
            }
            for (k, child) in m.iter_mut() {
                if k == "category" {
                    if child.as_str() == Some(old) {
                        *child = Value::from(new);
                    }
                } else {
                    rename_in(child, old, new);
                }
            }
        }
        Value::Array(items) => {
            let had_new = items.iter().any(|i| i.as_str() == Some(new));
            let mut seen_new = had_new;
            items.retain_mut(|i| {
                if i.as_str() == Some(old) {
                    if seen_new {
                        return false;
                    }
                    *i = Value::from(new);
                    seen_new = true;
                }
                true
            });
            for i in items.iter_mut() {
                rename_in(i, old, new);
            }
        }
        _ => {}
    }
}

fn locked(name: &str) -> bool {
    name.eq_ignore_ascii_case(crate::transfers::CATEGORY)
}

impl App {
    fn json_setting<T: for<'de> Deserialize<'de> + Default>(&self, key: &str) -> T {
        self.db
            .get_setting(key)
            .ok()
            .flatten()
            .and_then(|j| serde_json::from_str(&j).ok())
            .unwrap_or_default()
    }

    fn put_json<T: Serialize>(&self, key: &str, v: &T) -> Result<(), String> {
        let json = serde_json::to_string(v).map_err(|e| e.to_string())?;
        self.db.set_setting(key, &json).map_err(|e| e.to_string())
    }

    pub(crate) fn hidden_categories(&self) -> Vec<String> {
        self.json_setting(HIDDEN_KEY)
    }

    /// Apply saved renames to the built-in rules (they are rebuilt at every start).
    pub(crate) fn apply_category_aliases(&mut self) {
        let aliases: Vec<(String, String)> = self.json_setting(ALIASES_KEY);
        for (old, new) in aliases {
            self.rules.rename_category(&old, &new, false);
        }
    }

    /// Every category the ledger or the rules know, with how much uses it.
    pub fn category_list(&self) -> Result<Vec<CategoryRow>, String> {
        let hidden = self.hidden_categories();
        let groups: BTreeMap<String, String> = self.json_setting(GROUPS_KEY);
        let mut by_name: BTreeMap<String, (String, i64)> = BTreeMap::new();
        for (n, k, c) in self.db.category_usage().map_err(|e| e.to_string())? {
            by_name.insert(n, (k, c));
        }
        let income = self.rules.income_categories();
        for n in self.rules.category_names() {
            by_name.entry(n.clone()).or_insert_with(|| {
                let kind = if income.contains(&n) {
                    "income"
                } else {
                    "expense"
                };
                (kind.to_string(), 0)
            });
        }
        by_name
            .entry(crate::transfers::CATEGORY.to_string())
            .or_insert(("transfer".into(), 0));
        Ok(by_name
            .into_iter()
            .map(|(name, (kind, lines))| CategoryRow {
                hidden: hidden.contains(&name),
                group: groups.get(&name).cloned(),
                locked: locked(&name),
                name,
                kind,
                lines,
            })
            .collect())
    }

    /// Add a category so it can be picked before any transaction uses it.
    pub fn add_category(&self, name: &str, kind: &str, group: Option<&str>) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Enter a name for the category.".into());
        }
        if locked(name) {
            return Err("Transfer is Golden's own category.".into());
        }
        self.db
            .add_category(name, kind)
            .map_err(|e| e.to_string())?;
        if let Some(g) = group {
            self.set_category_group(name, Some(g))?;
        }
        Ok(())
    }

    /// Rename a category everywhere it is used, remembered rules included.
    pub fn rename_category(&mut self, old: &str, new: &str) -> Result<(), String> {
        let (old, new) = (old.trim(), new.trim());
        if new.is_empty() {
            return Err("Enter the new name.".into());
        }
        if old == new {
            return Ok(());
        }
        if locked(old) || locked(new) {
            return Err("Transfer is Golden's own category and can't be renamed.".into());
        }
        if self.category_list()?.iter().any(|c| c.name == new) {
            return Err(format!(
                "{new} is already a category. Merge the two instead."
            ));
        }
        self.db
            .rename_category(old, new)
            .map_err(|e| e.to_string())?;
        self.follow_name(old, new, true)?;
        Ok(())
    }

    /// Move everything from `from` into `into` and remove `from`. `rewrite_rules` decides
    /// whether the person's remembered rules for `from` now file into `into`; when it is
    /// false those rules keep the old name and will bring the category back on a match.
    pub fn merge_category(
        &mut self,
        from: &str,
        into: &str,
        rewrite_rules: bool,
    ) -> Result<MergeResult, String> {
        let (from, into) = (from.trim(), into.trim());
        if from == into || into.is_empty() {
            return Err("Choose a different category to merge into.".into());
        }
        if locked(from) || locked(into) {
            return Err("Transfer is Golden's own category and can't be merged.".into());
        }
        let moved = self
            .db
            .merge_category(from, into)
            .map_err(|e| e.to_string())?;
        let rules_rewritten = self.follow_name(from, into, rewrite_rules)?;
        Ok(MergeResult {
            moved,
            rules_rewritten,
        })
    }

    /// Point every saved setting, the built-in rules and (with `user_rules`) the remembered
    /// rules at the new name.
    fn follow_name(&mut self, old: &str, new: &str, user_rules: bool) -> Result<usize, String> {
        for key in NAMED_SETTINGS.into_iter().chain([HIDDEN_KEY, GROUPS_KEY]) {
            let Some(json) = self.db.get_setting(key).map_err(|e| e.to_string())? else {
                continue;
            };
            let Ok(mut v) = serde_json::from_str::<Value>(&json) else {
                continue;
            };
            rename_in(&mut v, old, new);
            self.put_json(key, &v)?;
        }
        let mut aliases: Vec<(String, String)> = self.json_setting(ALIASES_KEY);
        aliases.push((old.to_string(), new.to_string()));
        self.put_json(ALIASES_KEY, &aliases)?;
        let changed = self.rules.rename_category(old, new, user_rules);
        if changed > 0 {
            self.put_json(RULES_KEY, &self.rules.user_rules())?;
        }
        Ok(changed)
    }

    /// Hide a category from the pickers (its lines keep it), or show it again.
    pub fn set_category_hidden(&self, name: &str, hidden: bool) -> Result<(), String> {
        if locked(name) {
            return Err("Transfer is Golden's own category and stays visible.".into());
        }
        let mut list = self.hidden_categories();
        list.retain(|n| n != name);
        if hidden {
            list.push(name.to_string());
            list.sort();
        }
        self.put_json(HIDDEN_KEY, &list)
    }

    /// Put a category in a group (like "Home" or "Fun"), or none.
    pub fn set_category_group(&self, name: &str, group: Option<&str>) -> Result<(), String> {
        let mut groups: BTreeMap<String, String> = self.json_setting(GROUPS_KEY);
        match group.map(str::trim).filter(|g| !g.is_empty()) {
            Some(g) => groups.insert(name.to_string(), g.to_string()),
            None => groups.remove(name),
        };
        self.put_json(GROUPS_KEY, &groups)
    }
}

#[cfg(test)]
mod tests {
    use super::rename_in;
    use serde_json::json;

    #[test]
    fn renames_keys_fields_and_list_items() {
        let mut v = json!({"monthly": {"Food": 100, "Dining": 50}, "rollover": ["Dining", "Fun"]});
        rename_in(&mut v, "Dining", "Food");
        assert_eq!(
            v,
            json!({"monthly": {"Food": 150}, "rollover": ["Food", "Fun"]})
        );
        let mut r = json!([{"category": "Dining", "contains": "x"}]);
        rename_in(&mut r, "Dining", "Food");
        assert_eq!(r, json!([{"category": "Food", "contains": "x"}]));
        let mut kinds = json!({"Dining": "flexible", "Food": "fixed"});
        rename_in(&mut kinds, "Dining", "Food");
        assert_eq!(kinds, json!({"Food": "fixed"}));
        let mut both = json!(["Food", "Dining"]);
        rename_in(&mut both, "Dining", "Food");
        assert_eq!(both, json!(["Food"]));
    }
}
