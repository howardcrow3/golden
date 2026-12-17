//! Base plan and alternate plans.
//!
//! The Base plan is what Golden holds in its settings: the household, goals and so on. An
//! alternate plan is a saved scenario (see [`crate::scenarios`]) that keeps only how it differs
//! from the Base plan, item by item (see [`crate::overlay`]), plus any what-if changes it was
//! saved with. What actually happened (transactions, balances, documents, budgets) is never
//! per plan.
//!
//! To make a new kind of plan item plan-aware:
//! 1. give each item a stable `id` field (`#[serde(default, skip_serializing_if =
//!    "String::is_empty")] pub id: String`), filled on save with
//!    [`crate::household::fill_item_ids`];
//! 2. add its setting key and list fields to [`SCOPED`];
//! 3. read it through [`App::plan_setting`] (or a typed helper such as
//!    [`App::household_for`]) with the plan being viewed, not straight from settings;
//! 4. save edits made while viewing an alternate with [`App::save_plan_setting`].
use crate::household::Household;
use crate::overlay::{self, SettingDiff};
use crate::scenarios::SavedScenario;
use crate::App;
use chrono::NaiveDate;
use fin_plan::quickplan;
use serde::Serialize;
use serde_json::Value;

/// What the plans panel shows for the Base plan.
pub const BASE_NAME: &str = "Base plan";

/// The plan being viewed.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ViewedPlan {
    /// None for the Base plan.
    pub id: Option<u32>,
    pub name: String,
}

/// One plan in the plans panel: the Base plan first (id None), then each alternate.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanCard {
    pub id: Option<u32>,
    pub name: String,
    /// When the alternate last changed (YYYY-MM-DD); empty for the Base plan and old scenarios.
    pub updated: String,
    /// Share of trials that last, 0 to 1; None when the plan can't run (see `problem`).
    pub success_rate: Option<f64>,
    pub problem: Option<String>,
    /// The plan being viewed.
    pub viewing: bool,
}

fn dollars(cents: i64) -> String {
    let d = cents.abs() / 100;
    let s = d.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    format!("{}${out}", if cents < 0 { "-" } else { "" })
}

/// How an alternate's household differs from the Base plan's, in short plain sentences, for
/// the compare view and the plans sheet. Empty when they are the same.
pub fn differences(base: &Household, alt: &Household) -> Vec<String> {
    differences_inner(base, alt)
}

/// What a plan column says about an alternate: its what-if wording when it is only what-if
/// changes, else how it differs from the Base plan.
pub(crate) fn describe(base: &Household, alt: &Household, s: &SavedScenario) -> Vec<String> {
    if s.diffs.is_empty() && !s.descriptions.is_empty() {
        s.descriptions.clone()
    } else {
        differences(base, alt)
    }
}

fn differences_inner(base: &Household, alt: &Household) -> Vec<String> {
    let mut out = vec![];
    for p in &alt.people {
        let b = base
            .people
            .iter()
            .find(|b| b.id == p.id && !p.id.is_empty());
        match b {
            Some(b) if b.retire_age != p.retire_age => out.push(format!(
                "{}: retire at {} (Base {})",
                p.name, p.retire_age, b.retire_age
            )),
            Some(b) if b.ss_annual_cents != p.ss_annual_cents => out.push(format!(
                "{}: Social Security {} a year (Base {})",
                p.name,
                dollars(p.ss_annual_cents),
                dollars(b.ss_annual_cents)
            )),
            _ => {}
        }
    }
    if alt.spending_cents != base.spending_cents {
        out.push(format!(
            "Spending {} a year (Base {})",
            dollars(alt.spending_cents),
            dollars(base.spending_cents)
        ));
    }
    if alt.state != base.state {
        out.push(format!("Lives in {} (Base {})", alt.state, base.state));
    }
    if alt.move_to != base.move_to {
        match &alt.move_to {
            Some(m) => out.push(format!("Moves to {} in {}", m.state, m.year)),
            None => out.push("No move".into()),
        }
    }
    if alt.home != base.home {
        match (&alt.home, &base.home) {
            (Some(h), _)
                if h.sell_year.is_some()
                    && base.home.as_ref().and_then(|b| b.sell_year) != h.sell_year =>
            {
                out.push(format!(
                    "Sells the home in {}",
                    h.sell_year.unwrap_or_default()
                ))
            }
            (None, Some(_)) => out.push("No home".into()),
            _ => out.push("Home details differ".into()),
        }
    }
    for (k, v) in &alt.picks {
        if base.picks.get(k) != Some(v) {
            out.push(format!("{}: {v}", k.replace('_', " ")));
        }
    }
    for k in base.picks.keys() {
        if !alt.picks.contains_key(k) {
            out.push(format!("{}: the likeliest", k.replace('_', " ")));
        }
    }
    if alt.spending_rule != base.spending_rule {
        out.push(format!(
            "Spending rule: {}",
            alt.spending_rule.replace('_', " ")
        ));
    }
    if alt.withdrawal_order != base.withdrawal_order {
        out.push(format!(
            "Withdrawal order: {}",
            alt.withdrawal_order.replace('_', " ")
        ));
    }
    macro_rules! items {
        ($list:ident, $name:expr, $what:expr) => {
            for a in &alt.$list {
                match base.$list.iter().find(|b| !b.id.is_empty() && b.id == a.id) {
                    None => out.push(format!("Adds {} {}", $what, $name(a))),
                    Some(b) if b != a => out.push(format!("Changes {} {}", $what, $name(a))),
                    _ => {}
                }
            }
            for b in &base.$list {
                if !alt.$list.iter().any(|a| !b.id.is_empty() && a.id == b.id) {
                    out.push(format!("Leaves out {} {}", $what, $name(b)));
                }
            }
        };
    }
    items!(
        streams,
        |s: &crate::household::StreamRow| s.label.clone(),
        "income"
    );
    items!(
        events,
        |e: &crate::household::EventRow| format!("{} ({})", e.label, e.year),
        "event"
    );
    items!(
        children,
        |c: &crate::household::ChildRow| c.name.clone(),
        "child"
    );
    if out.is_empty() && alt != base {
        out.push("Other details differ".into());
    }
    out
}

/// Whether one Base item is in one alternate plan, for the "In plans" control.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ItemInPlan {
    pub plan: u32,
    pub name: String,
    pub included: bool,
    /// The alternate changed some of this item's fields.
    pub changed: bool,
}

/// Everything needed to score each plan without holding the app lock.
pub struct CardsPrep {
    cards: Vec<(PlanCard, Result<crate::scenarios::Plan, String>)>,
}

impl CardsPrep {
    pub fn run(self, runs: usize) -> Vec<PlanCard> {
        self.cards
            .into_iter()
            .map(|(mut card, plan)| {
                match plan.and_then(|(p, picks)| quickplan::run_plan(&p, &picks, runs)) {
                    Ok(r) => card.success_rate = Some(r.success_rate),
                    Err(e) => card.problem = Some(e),
                }
                card
            })
            .collect()
    }
}

/// Plan settings an alternate plan can differ in: the setting key, then the fields that hold
/// lists of items with ids ("" when the setting is itself a list).
pub const SCOPED: &[(&str, &[&str])] = &[
    (
        "household",
        &[
            "people",
            "streams",
            "events",
            "children",
            "replacements",
            "studentLoans",
        ],
    ),
    ("goals", &[""]),
    // Planned budget amounts for future months (personal and business). No item lists: an
    // alternate keeps a merge patch of the cells it changed.
    ("budget.plan", &[]),
    ("budget.plan.business", &[]),
];

/// The plan being viewed: a saved scenario's id, or nothing for the Base plan.
const ACTIVE_KEY: &str = "plans.active";

/// The list fields of a plan setting, or None when the setting isn't per plan.
pub fn scoped_lists(key: &str) -> Option<&'static [&'static str]> {
    SCOPED.iter().find(|(k, _)| *k == key).map(|(_, l)| *l)
}

/// A setting that was never saved, as an alternate builds on it.
fn empty_setting(lists: &[&str]) -> Value {
    if lists.contains(&"") {
        Value::Array(vec![])
    } else {
        Value::Object(Default::default())
    }
}

/// The household fields that hold birth dates, per item list.
const BIRTH_FIELDS: &[(&str, &[&str])] = &[
    ("people", &["birthDate"]),
    ("children", &["birthDate", "birthYear"]),
];

/// Copy each person's and child's birth date from `from` to the same person (by id) in `to`.
/// Returns whether anything changed.
pub(crate) fn copy_birth_dates(from: &Household, to: &mut Household) -> bool {
    let mut changed = false;
    for p in &from.people {
        if let Some(t) = to
            .people
            .iter_mut()
            .find(|t| !p.id.is_empty() && t.id == p.id)
        {
            if t.birth_date != p.birth_date {
                t.birth_date = p.birth_date.clone();
                changed = true;
            }
        }
    }
    for c in &from.children {
        if let Some(t) = to
            .children
            .iter_mut()
            .find(|t| !c.id.is_empty() && t.id == c.id)
        {
            if t.birth_date != c.birth_date || t.birth_year != c.birth_year {
                t.birth_date = c.birth_date.clone();
                t.birth_year = c.birth_year;
                changed = true;
            }
        }
    }
    changed
}

/// Three-way merge of a screen's edits: what changed between `loaded` (as the screen read it)
/// and `edited` is applied to `current` (as stored now). Fields the screen did not touch keep
/// their current values; items are matched by id.
pub fn merge_household_edit(
    current: &Household,
    loaded: &Household,
    edited: &Household,
) -> Result<Household, String> {
    let lists = scoped_lists("household").expect("household is per plan");
    let to = |h: &Household| serde_json::to_value(h).map_err(|e| e.to_string());
    let d = overlay::diff(
        &to(loaded)?,
        &to(edited)?,
        lists,
        crate::household::new_item_id,
    );
    let merged = overlay::resolve(&to(current)?, &d, lists);
    serde_json::from_value(merged).map_err(|e| e.to_string())
}

pub(crate) fn resolve_household(base: &Household, s: &SavedScenario) -> Result<Household, String> {
    let Some(d) = s.diffs.get("household") else {
        return Ok(base.clone());
    };
    let lists = scoped_lists("household").expect("household is per plan");
    let b = serde_json::to_value(base).map_err(|e| e.to_string())?;
    let v = overlay::resolve(&b, d, lists);
    serde_json::from_value(v).map_err(|e| format!("{} can't be read: {e}", s.name))
}

impl App {
    /// The Base plan and every alternate, ready to score for the plans panel.
    pub fn prepare_plan_cards(&self, today: NaiveDate) -> Result<CardsPrep, String> {
        let viewing = self.active_plan()?;
        let base = self.household()?;
        let plan_of = |h: &Household| -> Result<crate::scenarios::Plan, String> {
            Ok((h.plan_input(today)?, h.picks.clone()))
        };
        let mut cards = vec![(
            PlanCard {
                id: None,
                name: BASE_NAME.into(),
                updated: String::new(),
                success_rate: None,
                problem: None,
                viewing: viewing.is_none(),
            },
            plan_of(&base),
        )];
        for s in self.list_scenarios()? {
            let plan = crate::scenarios::alt_household(&base, &s).and_then(|h| plan_of(&h));
            cards.push((
                PlanCard {
                    id: Some(s.id),
                    name: s.name.clone(),
                    updated: s.updated.clone(),
                    success_rate: None,
                    problem: None,
                    viewing: viewing == Some(s.id),
                },
                plan,
            ));
        }
        Ok(CardsPrep { cards })
    }

    fn check_list(key: &str, list: &str) -> Result<(), String> {
        match scoped_lists(key) {
            Some(lists) if lists.contains(&list) => Ok(()),
            _ => Err("Those items are the same in every plan.".into()),
        }
    }

    /// Which alternate plans have one Base item (all of them unless left out).
    pub fn item_plans(&self, key: &str, list: &str, id: &str) -> Result<Vec<ItemInPlan>, String> {
        Self::check_list(key, list)?;
        Ok(self
            .list_scenarios()?
            .into_iter()
            .map(|s| {
                let entry = s
                    .diffs
                    .get(key)
                    .and_then(|d| d.lists.get(list))
                    .and_then(|l| l.iter().find(|(i, _)| i == id).map(|(_, d)| d.clone()));
                ItemInPlan {
                    plan: s.id,
                    name: s.name,
                    included: !matches!(entry, Some(overlay::ItemDiff::Out)),
                    changed: matches!(entry, Some(overlay::ItemDiff::Changed { .. })),
                }
            })
            .collect())
    }

    /// Put one Base item in exactly the alternate plans listed and leave it out of the rest.
    /// An alternate that changed the item keeps its changes while the item stays in.
    pub fn set_item_plans(
        &self,
        key: &str,
        list: &str,
        id: &str,
        include: &[u32],
    ) -> Result<Vec<ItemInPlan>, String> {
        self.require_edit()?;
        Self::check_list(key, list)?;
        let today = (self.clock)().to_string();
        let mut all = self.list_scenarios()?;
        for s in &mut all {
            let want = include.contains(&s.id);
            let d = s.diffs.entry(key.to_string()).or_default();
            let l = d.lists.entry(list.to_string()).or_default();
            let at = l.iter().position(|(i, _)| i == id);
            let is_out = at.is_some_and(|k| matches!(l[k].1, overlay::ItemDiff::Out));
            let mut changed = false;
            if want && is_out {
                l.remove(at.expect("found"));
                changed = true;
            } else if !want && !is_out {
                match at {
                    Some(k) => l[k].1 = overlay::ItemDiff::Out,
                    None => l.push((id.to_string(), overlay::ItemDiff::Out)),
                }
                changed = true;
            }
            if l.is_empty() {
                d.lists.remove(list);
            }
            if d.is_empty() {
                s.diffs.remove(key);
            }
            if changed {
                s.updated = today.clone();
            }
        }
        let json = serde_json::to_string(&all).map_err(|e| e.to_string())?;
        self.db
            .set_setting("scenarios", &json)
            .map_err(|e| e.to_string())?;
        self.item_plans(key, list, id)
    }

    /// Make an alternate's version of one item the Base plan's: the Base plan takes it (as a new
    /// item when only the alternate had it), the alternate stops differing on it, and every other
    /// alternate that didn't change the item gets it too.
    pub fn use_in_base(&self, plan: u32, key: &str, list: &str, id: &str) -> Result<(), String> {
        self.require_edit()?;
        Self::check_list(key, list)?;
        let lists = scoped_lists(key).expect("checked");
        let items_of = |v: &Value| -> Option<Vec<Value>> {
            let l = if list.is_empty() {
                Some(v)
            } else {
                v.get(list)
            };
            l.and_then(|l| l.as_array().cloned())
        };
        let alt = self
            .plan_setting(Some(plan), key)?
            .ok_or("That plan has nothing saved there.")?;
        let item = items_of(&alt)
            .unwrap_or_default()
            .into_iter()
            .find(|x| x.get("id").and_then(Value::as_str) == Some(id))
            .ok_or("That item isn't in this plan.")?;
        let mut base = self
            .plan_setting(None, key)?
            .unwrap_or_else(|| empty_setting(lists));
        let mut items = items_of(&base).unwrap_or_default();
        match items
            .iter_mut()
            .find(|x| x.get("id").and_then(Value::as_str) == Some(id))
        {
            Some(x) => *x = item,
            None => items.push(item),
        }
        if list.is_empty() {
            base = Value::Array(items);
        } else {
            base.as_object_mut()
                .ok_or("That setting can't be read.")?
                .insert(list.to_string(), Value::Array(items));
        }
        if key == "household" {
            let h: Household = serde_json::from_value(base).map_err(|e| e.to_string())?;
            self.save_household(&h)?;
        } else {
            let json = serde_json::to_string(&base).map_err(|e| e.to_string())?;
            self.db.set_setting(key, &json).map_err(|e| e.to_string())?;
        }
        let mut all = self.list_scenarios()?;
        if let Some(s) = all.iter_mut().find(|s| s.id == plan) {
            if let Some(d) = s.diffs.get_mut(key) {
                if let Some(l) = d.lists.get_mut(list) {
                    l.retain(|(i, _)| i != id);
                    if l.is_empty() {
                        d.lists.remove(list);
                    }
                }
                if d.is_empty() {
                    s.diffs.remove(key);
                }
            }
            s.updated = (self.clock)().to_string();
        }
        let json = serde_json::to_string(&all).map_err(|e| e.to_string())?;
        self.db
            .set_setting("scenarios", &json)
            .map_err(|e| e.to_string())
    }

    /// For the alternate being viewed: which of its items it changed ("changed") or has on its
    /// own ("added"). Items missing here are the same as in the Base plan.
    pub fn item_states(
        &self,
        plan: u32,
        key: &str,
        list: &str,
    ) -> Result<std::collections::BTreeMap<String, String>, String> {
        Self::check_list(key, list)?;
        let s = self.scenario(plan)?;
        Ok(s.diffs
            .get(key)
            .and_then(|d| d.lists.get(list))
            .map(|l| {
                l.iter()
                    .filter_map(|(id, d)| match d {
                        overlay::ItemDiff::Changed { .. } => Some((id.clone(), "changed".into())),
                        overlay::ItemDiff::Added { .. } => Some((id.clone(), "added".into())),
                        overlay::ItemDiff::Out => None,
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    fn scenario(&self, id: u32) -> Result<SavedScenario, String> {
        self.list_scenarios()?
            .into_iter()
            .find(|s| s.id == id)
            .ok_or_else(|| "That plan no longer exists.".to_string())
    }

    /// The plan being viewed: None for the Base plan. A plan that was deleted reads as Base.
    pub fn active_plan(&self) -> Result<Option<u32>, String> {
        let id = self
            .db
            .get_setting(ACTIVE_KEY)
            .map_err(|e| e.to_string())?
            .and_then(|s| s.parse::<u32>().ok());
        Ok(match id {
            Some(id) if self.list_scenarios()?.iter().any(|s| s.id == id) => Some(id),
            _ => None,
        })
    }

    /// The plan being viewed, with its name, for screens that show which plan they edit.
    pub fn viewed_plan(&self) -> Result<ViewedPlan, String> {
        Ok(match self.active_plan()? {
            None => ViewedPlan {
                id: None,
                name: BASE_NAME.to_string(),
            },
            Some(id) => ViewedPlan {
                id: Some(id),
                name: self.scenario(id)?.name,
            },
        })
    }

    /// Switch the plan being viewed (None for the Base plan).
    pub fn set_active_plan(&self, plan: Option<u32>) -> Result<(), String> {
        if let Some(id) = plan {
            self.scenario(id)?;
        }
        let v = plan.map(|id| id.to_string()).unwrap_or_default();
        self.db
            .set_setting(ACTIVE_KEY, &v)
            .map_err(|e| e.to_string())
    }

    /// The household of the plan being viewed: what projections run on.
    pub fn viewed_household(&self) -> Result<Household, String> {
        self.household_for(self.active_plan()?)
    }

    /// Save the household into the plan being viewed.
    pub fn save_viewed_household(&self, h: &Household) -> Result<(), String> {
        self.save_household_in(self.active_plan()?, h)
    }

    /// The household as one plan sees it: the Base plan for None.
    pub fn household_for(&self, plan: Option<u32>) -> Result<Household, String> {
        let base = self.household()?;
        match plan {
            None => Ok(base),
            Some(id) => crate::scenarios::alt_household(&base, &self.scenario(id)?),
        }
    }

    /// One plan setting as a plan sees it (None when it was never saved). Settings that aren't
    /// per plan read the same in every plan.
    pub fn plan_setting(&self, plan: Option<u32>, key: &str) -> Result<Option<Value>, String> {
        if key == "household" {
            let h = self.household_for(plan)?;
            return serde_json::to_value(h).map(Some).map_err(|e| e.to_string());
        }
        let raw = self.db.get_setting(key).map_err(|e| e.to_string())?;
        let base: Option<Value> = match raw.filter(|r| !r.is_empty()) {
            Some(r) => Some(serde_json::from_str(&r).map_err(|e| e.to_string())?),
            None => None,
        };
        let (Some(id), Some(lists)) = (plan, scoped_lists(key)) else {
            return Ok(base);
        };
        let s = self.scenario(id)?;
        Ok(match (s.diffs.get(key), base) {
            (Some(d), base) => {
                let base = base.unwrap_or_else(|| empty_setting(lists));
                Some(overlay::resolve(&base, d, lists))
            }
            (None, base) => base,
        })
    }

    /// Save a plan setting as edited while viewing an alternate plan: only how it differs from
    /// the Base plan is kept, so later Base edits still reach it. The Base plan is unchanged.
    /// `edited` must be the whole setting as the alternate should see it.
    pub fn save_plan_setting(&self, plan: u32, key: &str, edited: &Value) -> Result<(), String> {
        self.require_edit()?;
        let lists = scoped_lists(key).ok_or("That setting is the same in every plan.")?;
        let base = match key {
            "household" => serde_json::to_value(self.household()?).map_err(|e| e.to_string())?,
            _ => match self.db.get_setting(key).map_err(|e| e.to_string())? {
                Some(raw) if !raw.is_empty() => {
                    serde_json::from_str(&raw).map_err(|e| e.to_string())?
                }
                _ => empty_setting(lists),
            },
        };
        let d = overlay::diff(&base, edited, lists, crate::household::new_item_id);
        let mut list = self.list_scenarios()?;
        let s = list
            .iter_mut()
            .find(|s| s.id == plan)
            .ok_or("That plan no longer exists.")?;
        if key == "household" {
            // Check the alternate still makes a plan. Its what-if changes are already in
            // `edited` (it was read through `household_for`), so they now live in the diff.
            let mut h: Household = serde_json::from_value(overlay::resolve(&base, &d, lists))
                .map_err(|e| e.to_string())?;
            h.state = h.state.to_ascii_uppercase();
            h.validate((self.clock)())?;
            s.changes.clear();
        }
        if d.is_empty() {
            s.diffs.remove(key);
        } else {
            s.diffs.insert(key.to_string(), d);
        }
        s.updated = (self.clock)().to_string();
        let json = serde_json::to_string(&list).map_err(|e| e.to_string())?;
        self.db
            .set_setting("scenarios", &json)
            .map_err(|e| e.to_string())
    }

    /// Save the household in one plan: the Base plan for None.
    ///
    /// Birth dates are facts, not plan choices: one changed while viewing an alternate is saved
    /// to the Base plan, so every plan (and the Base plan the person comes back to) has it.
    pub fn save_household_in(&self, plan: Option<u32>, h: &Household) -> Result<(), String> {
        match plan {
            None => self.save_household(h),
            Some(id) => {
                if self.household_is_saved()? {
                    let mut base = self.household()?;
                    if copy_birth_dates(h, &mut base) {
                        self.save_household(&base)?;
                    }
                }
                let v = serde_json::to_value(h).map_err(|e| e.to_string())?;
                self.save_plan_setting(id, "household", &v)
            }
        }
    }

    /// Save a screen's edits to the plan being viewed without undoing anything saved since the
    /// screen read the household. `loaded` is the household as the screen read it: only the
    /// fields the screen changed from it are written over what is stored now, so a screen that
    /// was left open never puts back an older birth date, income or balance. With no `loaded`
    /// (or nothing saved yet) the edits are saved as they are.
    pub fn save_household_edit(
        &self,
        edited: &Household,
        loaded: Option<&Household>,
    ) -> Result<(), String> {
        let plan = self.active_plan()?;
        let Some(loaded) = loaded.filter(|_| self.household_is_saved().unwrap_or(false)) else {
            return self.save_household_in(plan, edited);
        };
        let merged = merge_household_edit(&self.household_for(plan)?, loaded, edited)?;
        self.save_household_in(plan, &merged)
    }

    /// Once, for plans saved before birth dates were shared: a birth date an alternate plan
    /// changed moves to the Base plan (the most recently changed plan wins), and alternates stop
    /// holding birth dates of their own.
    pub(crate) fn share_birth_dates_once(&self) -> Result<(), String> {
        const DONE: &str = "plans.birth_dates_shared";
        if self
            .db
            .get_setting(DONE)
            .map_err(|e| e.to_string())?
            .is_some()
        {
            return Ok(());
        }
        let mut list = self.list_scenarios()?;
        let raw = self
            .db
            .get_setting("household")
            .map_err(|e| e.to_string())?;
        if let (Some(raw), false) = (raw, list.is_empty()) {
            let mut base: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
            let mut order: Vec<usize> = (0..list.len()).collect();
            order.sort_by(|&a, &b| list[a].updated.cmp(&list[b].updated));
            let mut moved = false;
            for i in order {
                let Some(d) = list[i].diffs.get_mut("household") else {
                    continue;
                };
                for (field, keys) in BIRTH_FIELDS {
                    let Some(items) = d.lists.get_mut(*field) else {
                        continue;
                    };
                    for (id, diff) in items.iter_mut() {
                        let overlay::ItemDiff::Changed { patch } = diff else {
                            continue;
                        };
                        let Some(p) = patch.as_object_mut() else {
                            continue;
                        };
                        for key in *keys {
                            let Some(v) = p.remove(*key) else { continue };
                            let target = base
                                .get_mut(*field)
                                .and_then(Value::as_array_mut)
                                .and_then(|l| {
                                    l.iter_mut().find(|x| {
                                        x.get("id").and_then(Value::as_str) == Some(id.as_str())
                                    })
                                })
                                .and_then(Value::as_object_mut);
                            if let Some(t) = target {
                                if v.is_null() {
                                    t.remove(*key);
                                } else {
                                    t.insert(key.to_string(), v);
                                }
                                moved = true;
                            }
                        }
                    }
                    items.retain(|(_, d)| {
                        !matches!(d, overlay::ItemDiff::Changed { patch } if patch.as_object().is_some_and(|o| o.is_empty()))
                    });
                }
                d.lists.retain(|_, l| !l.is_empty());
                if d.is_empty() {
                    list[i].diffs.remove("household");
                }
            }
            if moved {
                let json = serde_json::to_string(&base).map_err(|e| e.to_string())?;
                self.db
                    .set_setting("household", &json)
                    .map_err(|e| e.to_string())?;
            }
            let json = serde_json::to_string(&list).map_err(|e| e.to_string())?;
            self.db
                .set_setting("scenarios", &json)
                .map_err(|e| e.to_string())?;
        }
        self.db.set_setting(DONE, "1").map_err(|e| e.to_string())
    }

    /// Start a new alternate plan, the same as the Base plan until it is changed.
    pub fn new_plan(&self, name: &str) -> Result<SavedScenario, String> {
        self.require_edit()?;
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 60 {
            return Err("Give the plan a name of up to 60 characters.".into());
        }
        let mut list = self.list_scenarios()?;
        if list.len() >= crate::scenarios::MAX_SCENARIOS {
            return Err(format!(
                "You can keep up to {} alternate plans. Delete one first.",
                crate::scenarios::MAX_SCENARIOS
            ));
        }
        if list.iter().any(|s| s.name.eq_ignore_ascii_case(name)) {
            return Err("A plan with that name already exists.".into());
        }
        let s = SavedScenario {
            id: list.iter().map(|s| s.id).max().unwrap_or(0) + 1,
            name: name.to_string(),
            changes: vec![],
            descriptions: vec![],
            diffs: Default::default(),
            updated: (self.clock)().to_string(),
        };
        list.push(s.clone());
        let json = serde_json::to_string(&list).map_err(|e| e.to_string())?;
        self.db
            .set_setting("scenarios", &json)
            .map_err(|e| e.to_string())?;
        Ok(s)
    }
}

/// The differences an alternate keeps for one setting, for tests and the compare view.
pub fn diff_of<'a>(s: &'a SavedScenario, key: &str) -> Option<&'a SettingDiff> {
    s.diffs.get(key)
}
