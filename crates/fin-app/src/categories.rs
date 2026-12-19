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
/// The person's own order of categories (drag and drop): names, parents and children mixed.
const ORDER_KEY: &str = "categories.order";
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
    /// Its parent category, if it is a subcategory. Kept as `group` too for older screens.
    pub group: Option<String>,
    pub parent: Option<String>,
    /// Its subcategories, when it is a parent.
    pub children: Vec<String>,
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

    /// Starter category names the person renamed to something else: no longer offered.
    pub(crate) fn renamed_away(&self) -> Vec<String> {
        let aliases: Vec<(String, String)> = self.json_setting(ALIASES_KEY);
        aliases.into_iter().map(|(old, _)| old).collect()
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
        let parents = self.category_parents();
        let mut by_name: BTreeMap<String, (String, i64)> = BTreeMap::new();
        let mut income = self.rules.income_categories();
        income.extend(STARTER_INCOME.iter().map(|s| s.to_string()));
        let net: BTreeMap<String, i64> = self
            .db
            .category_net()
            .map_err(|e| e.to_string())?
            .into_iter()
            .collect();
        for (n, k, c) in self.db.category_usage().map_err(|e| e.to_string())? {
            // Filing a line makes an "expense" category; income rules or money that came in
            // say otherwise.
            let k = if locked(&n) {
                "transfer".to_string()
            } else if k == "expense"
                && (income.contains(&n) || net.get(&n).copied().unwrap_or(0) > 0)
            {
                "income".to_string()
            } else {
                k
            };
            by_name.insert(n, (k, c));
        }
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
        // Golden's starter categories are always offered, so a new household sees the tree,
        // income ones (Paycheck, Interest...) included. With "I have a business" on, that
        // includes the Schedule C business categories.
        for (c, _) in self.starter_parents() {
            let kind = if income.iter().any(|i| i == c) {
                "income"
            } else {
                "expense"
            };
            by_name.entry(c.to_string()).or_insert((kind.into(), 0));
        }
        for c in STARTER_INCOME {
            by_name.entry(c.to_string()).or_insert(("income".into(), 0));
        }
        if self.business_enabled() {
            by_name
                .entry(crate::business::BUSINESS_INCOME.to_string())
                .and_modify(|(k, _)| *k = "income".into())
                .or_insert(("income".into(), 0));
        }
        // A parent saved before it had a ledger row (older "groups") still shows, with its
        // children's kind.
        for (child, parent) in &parents {
            let kind = by_name.get(child).map(|(k, _)| k.clone());
            if let Some(kind) = kind {
                by_name.entry(parent.clone()).or_insert((kind, 0));
            }
        }
        by_name
            .entry(crate::transfers::CATEGORY.to_string())
            .or_insert(("transfer".into(), 0));
        let mut children: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (c, p) in &parents {
            children.entry(p.clone()).or_default().push(c.clone());
        }
        Ok(by_name
            .into_iter()
            .map(|(name, (kind, lines))| CategoryRow {
                hidden: hidden.contains(&name),
                group: parents.get(&name).cloned(),
                parent: parents.get(&name).cloned(),
                children: children.remove(&name).unwrap_or_default(),
                locked: locked(&name),
                name,
                kind,
                lines,
            })
            .collect())
    }

    /// Add a category so it can be picked before any transaction uses it, optionally as a
    /// subcategory of `group` (its parent).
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
        if let Some(g) = group.map(str::trim).filter(|g| !g.is_empty()) {
            self.set_category_parent(name, Some(g))?;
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
        // A starter parent nothing is filed in yet (like Food) can take a child's name.
        let real = self.db.category_names().map_err(|e| e.to_string())?;
        let ruled = self.rules.category_names();
        if self.category_list()?.iter().any(|c| {
            c.name == new && (c.lines > 0 || real.contains(&c.name) || ruled.contains(&c.name))
        }) {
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
        for key in NAMED_SETTINGS
            .into_iter()
            .chain([HIDDEN_KEY, GROUPS_KEY, ORDER_KEY])
        {
            let Some(json) = self.db.get_setting(key).map_err(|e| e.to_string())? else {
                continue;
            };
            let Ok(mut v) = serde_json::from_str::<Value>(&json) else {
                continue;
            };
            rename_in(&mut v, old, new);
            self.put_json(key, &v)?;
        }
        // Children follow their parent's new name.
        let mut parents: BTreeMap<String, String> = self.json_setting(GROUPS_KEY);
        let mut moved = false;
        for p in parents.values_mut() {
            if p == old {
                *p = new.to_string();
                moved = true;
            }
        }
        // A category can't be its own parent after a merge into its parent.
        let before = parents.len();
        parents.retain(|c, p| c != p);
        if moved || parents.len() != before {
            self.put_json(GROUPS_KEY, &parents)?;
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

    /// Older name for `set_category_parent`: groups became parent categories.
    pub fn set_category_group(&self, name: &str, group: Option<&str>) -> Result<(), String> {
        self.set_category_parent(name, group)
    }

    /// Every subcategory with its parent. Two levels only: a link whose parent is itself a
    /// subcategory, or that points a category at itself, is left out, so totals never climb
    /// more than one step and nothing is counted twice.
    pub fn category_parents(&self) -> BTreeMap<String, String> {
        effective_parents(&self.raw_parents())
    }

    /// Golden's starter parents with the person's choices on top ("" = top level by choice).
    fn raw_parents(&self) -> BTreeMap<String, String> {
        let mut raw: BTreeMap<String, String> = self
            .starter_parents()
            .map(|(c, p)| (c.to_string(), p.to_string()))
            .collect();
        let mine: BTreeMap<String, String> = self.json_setting(GROUPS_KEY);
        // A parent of the person's own wins over a starter link that would make it three levels.
        for p in mine.values() {
            if !p.is_empty() && !mine.contains_key(p) {
                raw.remove(p);
            }
        }
        raw.extend(mine);
        raw
    }

    /// Make `name` a subcategory of `parent`, or a top-level category with None. The parent
    /// becomes a category of the same kind when it is new. Refused for Transfer, for a parent
    /// that is itself a subcategory, for a category that already has subcategories, and for an
    /// income category under an expense one (or the other way round).
    pub fn set_category_parent(&self, name: &str, parent: Option<&str>) -> Result<(), String> {
        self.require_edit()?;
        let name = name.trim();
        if name.is_empty() {
            return Err("Choose a category.".into());
        }
        let mut mine: BTreeMap<String, String> = self.json_setting(GROUPS_KEY);
        let Some(parent) = parent.map(str::trim).filter(|p| !p.is_empty()) else {
            // "" keeps a starter category at the top level once the person moves it there.
            if self.starter_parents().any(|(c, _)| c == name) {
                mine.insert(name.to_string(), String::new());
            } else {
                mine.remove(name);
            }
            return self.put_json(GROUPS_KEY, &mine);
        };
        if parent == name {
            return Err("A category can't be its own parent.".into());
        }
        if locked(name) || locked(parent) {
            return Err("Transfer is Golden's own category and has no subcategories.".into());
        }
        let current = self.category_parents();
        if let Some(gp) = current.get(parent) {
            return Err(format!(
                "{parent} is already a subcategory of {gp}. Golden keeps two levels: pick a top-level category."
            ));
        }
        if current.values().any(|p| p == name) {
            return Err(format!(
                "{name} has its own subcategories, so it can't go under another category."
            ));
        }
        let kinds: BTreeMap<String, String> = self
            .category_list()?
            .into_iter()
            .map(|c| (c.name, c.kind))
            .collect();
        let kind = kinds.get(name).cloned().unwrap_or_else(|| "expense".into());
        match kinds.get(parent) {
            Some(pk) if *pk != kind && kind != "transfer" => {
                return Err(format!(
                    "{name} is {kind} and {parent} is {pk}: a subcategory has its parent's kind."
                ));
            }
            Some(_) => {}
            None => self
                .db
                .add_category(parent, &kind)
                .map_err(|e| e.to_string())?,
        }
        mine.insert(name.to_string(), parent.to_string());
        self.put_json(GROUPS_KEY, &mine)
    }
}

impl App {
    /// The saved category order (may be empty: then lists keep their own order).
    pub fn category_order(&self) -> Vec<String> {
        self.json_setting(ORDER_KEY)
    }

    /// Save the order categories are listed in.
    pub fn set_category_order(&self, names: &[String]) -> Result<(), String> {
        self.require_edit()?;
        let mut seen = std::collections::BTreeSet::new();
        let list: Vec<&String> = names
            .iter()
            .filter(|n| !n.trim().is_empty() && seen.insert(n.as_str()))
            .collect();
        self.put_json(ORDER_KEY, &list)
    }

    /// Drag and drop: put `name` under `parent` (None = top level) and save `order`, the
    /// list as the person now sees it, in one step. Refused like `set_category_parent` for a
    /// third level, in which case the order is left alone too.
    pub fn move_category(
        &self,
        name: &str,
        parent: Option<&str>,
        order: &[String],
    ) -> Result<(), String> {
        let name = name.trim();
        let parent = parent.map(str::trim).filter(|p| !p.is_empty());
        if self.category_parents().get(name).map(String::as_str) != parent {
            self.set_category_parent(name, parent)?;
        }
        // Keep the places of categories this list didn't show (another section, hidden ones).
        let mut full: Vec<String> = order.to_vec();
        for n in self.category_order() {
            if !full.contains(&n) {
                full.push(n);
            }
        }
        self.set_category_order(&full)
    }
}

/// Sort names by the saved order; names not in it keep their relative place after the others.
pub fn by_order(names: &mut [String], order: &[String]) {
    let rank = |n: &String| order.iter().position(|o| o == n).unwrap_or(usize::MAX);
    names.sort_by_key(rank);
}

/// Parents Golden starts with for its own categories, so totals roll up with no setup.
/// The person can move or clear any of them.
pub const DEFAULT_PARENTS: [(&str, &str); 30] = [
    ("Gross pay", "Pay"),
    ("Paycheck", "Pay"),
    ("Salary", "Pay"),
    ("Bonus", "Pay"),
    ("Federal income tax", "Payroll taxes"),
    ("State income tax", "Payroll taxes"),
    ("Local income tax", "Payroll taxes"),
    ("Social Security tax", "Payroll taxes"),
    ("Medicare tax", "Payroll taxes"),
    ("401(k)", "Paycheck deductions"),
    ("Roth 401(k)", "Paycheck deductions"),
    ("403(b)", "Paycheck deductions"),
    ("HSA", "Paycheck deductions"),
    ("Health insurance", "Paycheck deductions"),
    ("Dental insurance", "Paycheck deductions"),
    ("Vision insurance", "Paycheck deductions"),
    ("ESPP", "Paycheck deductions"),
    ("Other deductions", "Paycheck deductions"),
    ("Groceries", "Food"),
    ("Dining out", "Food"),
    ("Housing", "Home"),
    ("Mortgage", "Home"),
    ("Utilities", "Home"),
    ("Phone and internet", "Home"),
    ("Gas", "Transportation"),
    ("Transport", "Transportation"),
    ("Insurance", "Bills"),
    ("Subscriptions", "Bills"),
    ("Travel", "Fun"),
    ("Gifts", "Fun"),
];

/// Golden's starter income categories, offered from the first launch so money coming in (a net
/// paycheck, interest, a pension) has somewhere to go before any rule or line made them.
/// (Business income joins them while "I have a business" is on.)
pub const STARTER_INCOME: [&str; 11] = [
    "Pay",
    "Gross pay",
    "Paycheck",
    "Salary",
    "Bonus",
    "Interest",
    "Dividends",
    "Rental income",
    "Social Security",
    "Pension",
    "Other income",
];

/// Categories that mean pay: a regular deposit filed under one is a paycheck wherever it lands.
pub const PAY_CATEGORIES: [&str; 6] = ["Pay", "Gross pay", "Paycheck", "Salary", "Bonus", "Wages"];

/// True when `name` is one of the pay categories (any case).
pub fn is_pay_category(name: &str) -> bool {
    PAY_CATEGORIES
        .iter()
        .any(|p| p.eq_ignore_ascii_case(name.trim()))
}

impl App {
    /// Golden's starter subcategory links: the household ones, plus the business ones while
    /// "I have a business" is on.
    pub(crate) fn starter_parents(&self) -> impl Iterator<Item = (&'static str, &'static str)> {
        let business = if self.business_enabled() {
            &crate::business::BUSINESS_STARTERS[..]
        } else {
            &[][..]
        };
        DEFAULT_PARENTS.iter().chain(business.iter()).copied()
    }
}

/// Keep only links that make a two-level tree: no self links, and no parent that is itself
/// someone's child.
pub fn effective_parents(raw: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    raw.iter()
        .filter(|(c, p)| {
            c != p && !p.trim().is_empty() && !raw.contains_key(p.as_str()) && !locked(c)
        })
        .map(|(c, p)| (c.clone(), p.clone()))
        .collect()
}

/// Totals with each parent's subcategories added into it. Children keep their own amounts,
/// so sum only top-level rows (`top_level`) to get a grand total that counts each dollar once.
pub fn roll_up(
    totals: &BTreeMap<String, i64>,
    parents: &BTreeMap<String, String>,
) -> BTreeMap<String, i64> {
    let mut out = totals.clone();
    for (cat, cents) in totals {
        if let Some(p) = parents.get(cat) {
            *out.entry(p.clone()).or_insert(0) += cents;
        }
    }
    out
}

/// The category a total rolls up into: its parent, or itself.
pub fn top_of<'a>(cat: &'a str, parents: &'a BTreeMap<String, String>) -> &'a str {
    parents.get(cat).map(String::as_str).unwrap_or(cat)
}

#[cfg(test)]
mod tests {
    use super::{effective_parents, rename_in, roll_up, top_of};
    use std::collections::BTreeMap;

    fn m(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn effective_parents_keep_two_levels() {
        let raw = m(&[
            ("Groceries", "Food"),
            ("Food", "Living"),
            ("X", "X"),
            ("Transfer", "Food"),
        ]);
        // Food has a parent, so Groceries under Food would be a third level: dropped.
        assert_eq!(effective_parents(&raw), m(&[("Food", "Living")]));
    }

    #[test]
    fn roll_up_adds_children_once() {
        let parents = m(&[("Groceries", "Food"), ("Dining", "Food")]);
        let totals: BTreeMap<String, i64> =
            [("Groceries", 100), ("Dining", 50), ("Food", 7), ("Gas", 30)]
                .iter()
                .map(|(a, b)| (a.to_string(), *b))
                .collect();
        let r = roll_up(&totals, &parents);
        assert_eq!(r["Food"], 157);
        assert_eq!(r["Groceries"], 100);
        let grand: i64 = r
            .iter()
            .filter(|(k, _)| !parents.contains_key(*k))
            .map(|(_, v)| v)
            .sum();
        assert_eq!(grand, 187);
        assert_eq!(top_of("Dining", &parents), "Food");
        assert_eq!(top_of("Gas", &parents), "Gas");
    }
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
