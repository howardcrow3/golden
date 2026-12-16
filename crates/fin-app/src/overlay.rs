//! How an alternate plan differs from the Base plan, item by item.
//!
//! An alternate plan never copies the Base plan. For each plan setting (the household, goals and
//! so on) it keeps only what it changes:
//!
//! - plain fields (retirement spending, the state, assumption picks...) as a JSON merge patch,
//!   so a field the alternate never touched keeps following the Base plan;
//! - each list of items (income streams, planned events, children, goals...) item by item, by the
//!   item's stable `id`: left out, changed (only the fields that differ), or only in this plan.
//!
//! So when the Base plan changes, every alternate sees it, except where the alternate changed that
//! same field on purpose. Items without an id are shared by every plan.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// How one alternate differs from the Base plan for one item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ItemDiff {
    /// Left out of this plan.
    Out,
    /// In this plan with these fields changed (a JSON merge patch).
    Changed { patch: Value },
    /// Only in this plan.
    Added { item: Value },
}

/// How an alternate plan differs from the Base plan for one setting.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingDiff {
    /// Merge patch for everything but the item lists. None when nothing differs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patch: Option<Value>,
    /// Per item list (by its field name, "" for a setting that is itself a list), per item id.
    /// Added items keep the order they were added in, so they are a list.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lists: BTreeMap<String, Vec<(String, ItemDiff)>>,
}

impl SettingDiff {
    pub fn is_empty(&self) -> bool {
        self.patch.is_none() && self.lists.values().all(|l| l.is_empty())
    }
}

/// Apply an RFC 7386 JSON merge patch.
pub fn merge_patch(target: &mut Value, patch: &Value) {
    match patch {
        Value::Object(p) => {
            if !target.is_object() {
                *target = Value::Object(Map::new());
            }
            let t = target.as_object_mut().expect("object");
            for (k, v) in p {
                if v.is_null() {
                    t.remove(k);
                } else {
                    merge_patch(t.entry(k.clone()).or_insert(Value::Null), v);
                }
            }
        }
        other => *target = other.clone(),
    }
}

/// The merge patch that turns `base` into `edited`, or None when they are the same.
pub fn make_patch(base: &Value, edited: &Value) -> Option<Value> {
    if base == edited {
        return None;
    }
    match (base, edited) {
        (Value::Object(b), Value::Object(e)) => {
            let mut out = Map::new();
            for (k, bv) in b {
                match e.get(k) {
                    None => {
                        out.insert(k.clone(), Value::Null);
                    }
                    Some(ev) => {
                        if let Some(p) = make_patch(bv, ev) {
                            out.insert(k.clone(), p);
                        }
                    }
                }
            }
            for (k, ev) in e {
                if !b.contains_key(k) && !ev.is_null() {
                    out.insert(k.clone(), ev.clone());
                }
            }
            (!out.is_empty()).then_some(Value::Object(out))
        }
        // A null can't be said in a merge patch (it means "remove"), so a field set to null
        // reads as removed, which every plan setting treats the same.
        (_, Value::Null) => Some(Value::Null),
        _ => Some(edited.clone()),
    }
}

fn item_id(v: &Value) -> Option<&str> {
    v.get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

fn list_at<'a>(v: &'a Value, field: &str) -> Option<&'a Vec<Value>> {
    if field.is_empty() {
        v.as_array()
    } else {
        v.get(field).and_then(Value::as_array)
    }
}

fn set_list(v: &mut Value, field: &str, list: Vec<Value>) {
    if field.is_empty() {
        *v = Value::Array(list);
    } else if let Some(o) = v.as_object_mut() {
        o.insert(field.to_string(), Value::Array(list));
    }
}

fn without_lists(v: &Value, lists: &[&str]) -> Value {
    if lists.contains(&"") {
        return Value::Null;
    }
    let mut v = v.clone();
    if let Some(o) = v.as_object_mut() {
        for f in lists {
            o.remove(*f);
        }
    }
    v
}

fn resolve_list(base: &[Value], diffs: &[(String, ItemDiff)]) -> Vec<Value> {
    let by_id: BTreeMap<&str, &ItemDiff> = diffs.iter().map(|(k, d)| (k.as_str(), d)).collect();
    let mut out = vec![];
    for item in base {
        match item_id(item).and_then(|id| by_id.get(id)) {
            Some(ItemDiff::Out) => {}
            Some(ItemDiff::Changed { patch }) => {
                let mut it = item.clone();
                merge_patch(&mut it, patch);
                out.push(it);
            }
            _ => out.push(item.clone()),
        }
    }
    for (_, d) in diffs {
        if let ItemDiff::Added { item } = d {
            out.push(item.clone());
        }
    }
    out
}

/// The setting as the alternate plan sees it.
pub fn resolve(base: &Value, diff: &SettingDiff, lists: &[&str]) -> Value {
    let mut out = base.clone();
    if let Some(p) = &diff.patch {
        // The patch never names a list field, so lists stay as in the Base plan here.
        merge_patch(&mut out, p);
    }
    for field in lists {
        let empty = vec![];
        let base_list = list_at(base, field).unwrap_or(&empty);
        let resolved = match diff.lists.get(*field) {
            Some(d) => resolve_list(base_list, d),
            None => base_list.clone(),
        };
        if list_at(&out, field).is_some() || !resolved.is_empty() {
            set_list(&mut out, field, resolved);
        }
    }
    out
}

/// How `edited` differs from `base`, for saving an alternate plan. Items in `edited` with no id,
/// or an id the Base plan doesn't have, are only in this plan; they get an id from `new_id` when
/// they have none. Base items missing from `edited` are left out of this plan.
pub fn diff(
    base: &Value,
    edited: &Value,
    lists: &[&str],
    mut new_id: impl FnMut() -> String,
) -> SettingDiff {
    let patch = make_patch(&without_lists(base, lists), &without_lists(edited, lists));
    let mut out = SettingDiff {
        patch,
        lists: BTreeMap::new(),
    };
    for field in lists {
        let empty = vec![];
        let b = list_at(base, field).unwrap_or(&empty);
        let e = list_at(edited, field).unwrap_or(&empty);
        let base_by_id: BTreeMap<&str, &Value> = b
            .iter()
            .filter_map(|v| item_id(v).map(|id| (id, v)))
            .collect();
        // Items with no id are shared by every plan: an unchanged copy in `edited` is that
        // shared item, not a new one.
        let mut shared: Vec<&Value> = b.iter().filter(|v| item_id(v).is_none()).collect();
        let mut seen: Vec<String> = vec![];
        let mut d: Vec<(String, ItemDiff)> = vec![];
        for item in e {
            let id = item_id(item).map(str::to_string);
            if id.is_none() {
                if let Some(k) = shared.iter().position(|v| *v == item) {
                    shared.remove(k);
                    continue;
                }
            }
            match id
                .as_deref()
                .and_then(|i| base_by_id.get(i).map(|bv| (i, bv)))
            {
                Some((i, bv)) if !seen.iter().any(|s| s == i) => {
                    seen.push(i.to_string());
                    if let Some(p) = make_patch(bv, item) {
                        d.push((i.to_string(), ItemDiff::Changed { patch: p }));
                    }
                }
                _ => {
                    let mut it = item.clone();
                    let id = match id
                        .filter(|i| !seen.contains(i) && !base_by_id.contains_key(i.as_str()))
                    {
                        Some(i) => i,
                        None => {
                            let i = new_id();
                            if let Some(o) = it.as_object_mut() {
                                o.insert("id".into(), Value::String(i.clone()));
                            }
                            i
                        }
                    };
                    seen.push(id.clone());
                    d.push((id, ItemDiff::Added { item: it }));
                }
            }
        }
        for id in base_by_id.keys() {
            if !seen.iter().any(|s| s == id) {
                d.push((id.to_string(), ItemDiff::Out));
            }
        }
        if !d.is_empty() {
            out.lists.insert(field.to_string(), d);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const LISTS: &[&str] = &["streams"];

    fn counter() -> impl FnMut() -> String {
        let mut n = 0;
        move || {
            n += 1;
            format!("new{n}")
        }
    }

    fn base() -> Value {
        json!({
            "spending": 80, "state": "WA",
            "streams": [
                {"id": "a", "label": "Job", "cents": 100},
                {"id": "b", "label": "Rent", "cents": 20},
                {"label": "No id", "cents": 5}
            ]
        })
    }

    #[test]
    fn same_as_base_is_empty() {
        let d = diff(&base(), &base(), LISTS, counter());
        assert!(d.is_empty());
        assert_eq!(resolve(&base(), &d, LISTS), base());
    }

    #[test]
    fn round_trip_of_every_kind_of_change() {
        let edited = json!({
            "spending": 60, "state": "WA",
            "streams": [
                {"id": "a", "label": "Job", "cents": 120},
                {"label": "No id", "cents": 5},
                {"label": "Pension", "cents": 30}
            ]
        });
        let d = diff(&base(), &edited, LISTS, counter());
        assert_eq!(d.patch, Some(json!({"spending": 60})));
        let l = &d.lists["streams"];
        assert!(l.contains(&(
            "a".into(),
            ItemDiff::Changed {
                patch: json!({"cents": 120})
            }
        )));
        assert!(l.contains(&("b".into(), ItemDiff::Out)));
        // The item with no id is shared, so its unchanged copy is not added again.
        let added: Vec<_> = l
            .iter()
            .filter(|(_, d)| matches!(d, ItemDiff::Added { .. }))
            .collect();
        assert_eq!(added.len(), 1);
        let r = resolve(&base(), &d, LISTS);
        assert_eq!(r["spending"], json!(60));
        let labels: Vec<_> = r["streams"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["label"].as_str().unwrap().to_string())
            .collect();
        assert!(labels.contains(&"Job".into()));
        assert!(!labels.contains(&"Rent".into()));
        assert!(labels.contains(&"Pension".into()));
        // Every added item got an id.
        for (id, _) in added {
            assert!(id.starts_with("new"));
        }
    }

    #[test]
    fn base_edits_flow_through_unless_the_alternate_changed_that_field() {
        let edited = json!({
            "spending": 60, "state": "WA",
            "streams": [
                {"id": "a", "label": "Job", "cents": 120},
                {"id": "b", "label": "Rent", "cents": 20},
                {"label": "No id", "cents": 5}
            ]
        });
        let d = diff(&base(), &edited, LISTS, counter());
        let mut later = base();
        later["state"] = json!("OR");
        later["spending"] = json!(90);
        later["streams"][0]["label"] = json!("New job");
        later["streams"][0]["cents"] = json!(110);
        later["streams"][1]["cents"] = json!(25);
        let r = resolve(&later, &d, LISTS);
        assert_eq!(r["state"], json!("OR"), "untouched field follows Base");
        assert_eq!(
            r["spending"],
            json!(60),
            "the alternate's own spending stays"
        );
        assert_eq!(r["streams"][0]["label"], json!("New job"));
        assert_eq!(r["streams"][0]["cents"], json!(120));
        assert_eq!(r["streams"][1]["cents"], json!(25));
    }

    #[test]
    fn items_removed_from_base_disappear_and_new_base_items_appear() {
        let edited = json!({
            "spending": 80, "state": "WA",
            "streams": [{"id": "a", "label": "Job", "cents": 120}, {"label": "No id", "cents": 5}]
        });
        let d = diff(&base(), &edited, LISTS, counter());
        let later = json!({
            "spending": 80, "state": "WA",
            "streams": [{"id": "c", "label": "Side gig", "cents": 9}]
        });
        let r = resolve(&later, &d, LISTS);
        assert_eq!(
            r["streams"],
            json!([{"id": "c", "label": "Side gig", "cents": 9}])
        );
    }

    #[test]
    fn a_setting_that_is_a_list() {
        let b = json!([{"id": "g1", "name": "Car"}, {"id": "g2", "name": "Trip"}]);
        let e = json!([{"id": "g2", "name": "Big trip"}, {"name": "Boat"}]);
        let d = diff(&b, &e, &[""], counter());
        assert_eq!(d.patch, None);
        let r = resolve(&b, &d, &[""]);
        assert_eq!(
            r,
            json!([{"id": "g2", "name": "Big trip"}, {"name": "Boat", "id": "new1"}])
        );
    }

    #[test]
    fn duplicated_ids_become_a_new_item() {
        let e = json!({
            "spending": 80, "state": "WA",
            "streams": [
                {"id": "a", "label": "Job", "cents": 100},
                {"id": "a", "label": "Job copy", "cents": 100},
                {"id": "b", "label": "Rent", "cents": 20},
                {"label": "No id", "cents": 5}
            ]
        });
        let d = diff(&base(), &e, LISTS, counter());
        let r = resolve(&base(), &d, LISTS);
        assert_eq!(r["streams"].as_array().unwrap().len(), 4);
        assert_eq!(r["streams"][3]["id"], json!("new1"));
    }

    #[test]
    fn removed_optional_field_round_trips() {
        let b = json!({"home": {"value": 5}, "streams": []});
        let e = json!({"streams": []});
        let d = diff(&b, &e, LISTS, counter());
        assert_eq!(d.patch, Some(json!({"home": null})));
        assert_eq!(resolve(&b, &d, LISTS), e);
    }

    #[test]
    fn diff_serializes() {
        let d = diff(
            &base(),
            &json!({"spending": 1, "state": "WA", "streams": []}),
            LISTS,
            counter(),
        );
        let s = serde_json::to_string(&d).unwrap();
        let back: SettingDiff = serde_json::from_str(&s).unwrap();
        assert_eq!(back, d);
    }
}
