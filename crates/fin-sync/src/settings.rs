//! Settings merge entry by entry, so one partner adding a budget while the other edits a rule
//! keeps both. A setting's JSON is flattened into fields: an object's keys (and one level into
//! any object inside it), or a list's entries by their id field. A removed entry is sent as
//! null. Rebuilding starts from this computer's own value, so local order is kept and entries
//! the partner added are appended.
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Separates the parts of a field path (ids and names can hold any printable character).
pub const SEP: char = '\u{1f}';

/// How a setting's value is split into fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// One field holding the whole value.
    Whole,
    /// An object: each key is a field; an object inside is split one more level; a list of
    /// objects named in `lists` is split by that id field.
    Map {
        lists: &'static [(&'static str, &'static str)],
    },
    /// A list of objects, split by this id field.
    List(&'static str),
}

fn entry_id(v: &Value, id: &str) -> Option<String> {
    match v.get(id)? {
        Value::String(s) => Some(s.clone()),
        Value::Null => None,
        other => Some(other.to_string()),
    }
}

fn list_fields(prefix: &str, items: &[Value], id: &str, out: &mut BTreeMap<String, Value>) -> bool {
    if !items.iter().all(|i| entry_id(i, id).is_some()) {
        return false;
    }
    for i in items {
        out.insert(
            format!("{prefix}{}", entry_id(i, id).expect("checked")),
            i.clone(),
        );
    }
    true
}

/// The fields of a setting's value.
pub fn flatten(v: &Value, shape: Shape) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    match (shape, v) {
        (Shape::List(id), Value::Array(items)) => {
            if !list_fields("", items, id, &mut out) {
                out.insert(String::new(), v.clone());
            }
        }
        (Shape::Map { lists }, Value::Object(m)) => {
            for (k, x) in m {
                let list_id = lists.iter().find(|(f, _)| f == k).map(|(_, id)| *id);
                match (x, list_id) {
                    (Value::Array(items), Some(id))
                        if list_fields(&format!("{k}{SEP}"), items, id, &mut out) => {}
                    (Value::Object(inner), _) if !inner.is_empty() => {
                        for (s, y) in inner {
                            out.insert(format!("{k}{SEP}{s}"), y.clone());
                        }
                    }
                    _ => {
                        out.insert(k.clone(), x.clone());
                    }
                }
            }
        }
        _ => {
            out.insert(String::new(), v.clone());
        }
    }
    out
}

/// Fields that differ from what the household last agreed (`known`): changed or new entries,
/// and null for entries removed here.
pub fn diff(current: &BTreeMap<String, Value>, known: &Map<String, Value>) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for (k, v) in current {
        if known.get(k) != Some(v) {
            out.push((k.clone(), v.clone()));
        }
    }
    for (k, v) in known {
        if !current.contains_key(k) && !v.is_null() {
            out.push((k.clone(), Value::Null));
        }
    }
    out
}

fn put_in_list(list: &mut Vec<Value>, id_field: &str, id: &str, v: &Value) {
    let at = list
        .iter()
        .position(|x| entry_id(x, id_field).as_deref() == Some(id));
    match (at, v.is_null()) {
        (Some(i), true) => {
            list.remove(i);
        }
        (Some(i), false) => list[i] = v.clone(),
        (None, false) => list.push(v.clone()),
        (None, true) => {}
    }
}

/// Rebuild a setting from this computer's value and the merged fields.
pub fn rebuild(local: Option<&Value>, fields: &Map<String, Value>, shape: Shape) -> Value {
    match shape {
        Shape::Whole => fields
            .get("")
            .cloned()
            .or_else(|| local.cloned())
            .unwrap_or(Value::Null),
        Shape::List(id) => {
            if let Some(whole) = fields.get("") {
                return whole.clone();
            }
            let mut list = match local {
                Some(Value::Array(a)) => a.clone(),
                _ => Vec::new(),
            };
            for (k, v) in fields {
                put_in_list(&mut list, id, k, v);
            }
            Value::Array(list)
        }
        Shape::Map { lists } => {
            let mut obj = match local {
                Some(Value::Object(m)) => m.clone(),
                _ => Map::new(),
            };
            for (k, v) in fields {
                match k.split_once(SEP) {
                    None if v.is_null() => {
                        obj.remove(k);
                    }
                    None => {
                        obj.insert(k.clone(), v.clone());
                    }
                    Some((top, sub)) => {
                        if let Some((_, id)) = lists.iter().find(|(f, _)| *f == top) {
                            let slot = obj
                                .entry(top.to_string())
                                .or_insert_with(|| Value::Array(vec![]));
                            if !slot.is_array() {
                                *slot = Value::Array(vec![]);
                            }
                            put_in_list(slot.as_array_mut().expect("array"), id, sub, v);
                        } else {
                            let slot = obj
                                .entry(top.to_string())
                                .or_insert_with(|| Value::Object(Map::new()));
                            if !slot.is_object() {
                                *slot = Value::Object(Map::new());
                            }
                            let inner = slot.as_object_mut().expect("object");
                            if v.is_null() {
                                inner.remove(sub);
                            } else {
                                inner.insert(sub.to_string(), v.clone());
                            }
                        }
                    }
                }
            }
            Value::Object(obj)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const HH: Shape = Shape::Map {
        lists: &[("people", "id")],
    };

    fn known(m: &BTreeMap<String, Value>) -> Map<String, Value> {
        m.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    #[test]
    fn budgets_merge_by_category() {
        let base = json!({"monthly": {"Food": 500, "Fuel": 100}, "rollover": []});
        let known = known(&flatten(&base, HH));
        let a = json!({"monthly": {"Food": 600, "Fuel": 100}, "rollover": []});
        let b = json!({"monthly": {"Food": 500, "Fuel": 100, "Pets": 50}, "rollover": []});
        let mut merged = known.clone();
        for (k, v) in diff(&flatten(&a, HH), &known)
            .into_iter()
            .chain(diff(&flatten(&b, HH), &known))
        {
            merged.insert(k, v);
        }
        assert_eq!(
            rebuild(Some(&a), &merged, HH),
            json!({"monthly": {"Food": 600, "Fuel": 100, "Pets": 50}, "rollover": []})
        );
    }

    #[test]
    fn people_merge_by_id_and_a_removed_person_goes() {
        let base = json!({"people": [{"id": "p1", "name": "Ann"}, {"id": "p2", "name": "Bo"}], "state": "WA"});
        let k = known(&flatten(&base, HH));
        let mine = json!({"people": [{"id": "p1", "name": "Ann"}], "state": "WA"});
        let d = diff(&flatten(&mine, HH), &k);
        assert_eq!(d, vec![(format!("people{SEP}p2"), Value::Null)]);
        let mut merged = k.clone();
        merged.extend(d);
        merged.insert(format!("people{SEP}p3"), json!({"id": "p3", "name": "Cy"}));
        assert_eq!(
            rebuild(Some(&base), &merged, HH),
            json!({"people": [{"id": "p1", "name": "Ann"}, {"id": "p3", "name": "Cy"}], "state": "WA"})
        );
    }

    #[test]
    fn rule_lists_merge_by_their_id_field() {
        let shape = Shape::List("contains");
        let base = json!([{"contains": "shell", "category": "Fuel"}]);
        let k = known(&flatten(&base, shape));
        let mine = json!([{"contains": "shell", "category": "Gas"}, {"contains": "vet", "category": "Pets"}]);
        let d = diff(&flatten(&mine, shape), &k);
        assert_eq!(d.len(), 2);
        let mut merged = k;
        merged.extend(d);
        assert_eq!(rebuild(None, &merged, shape), mine);
    }

    #[test]
    fn values_that_dont_fit_the_shape_travel_whole() {
        assert_eq!(flatten(&json!(true), Shape::List("id")).len(), 1);
        let odd = json!([1, 2]);
        let f = flatten(&odd, Shape::List("id"));
        assert_eq!(rebuild(None, &known(&f), Shape::List("id")), odd);
        assert_eq!(
            rebuild(
                None,
                &known(&flatten(&json!("x"), Shape::Whole)),
                Shape::Whole
            ),
            json!("x")
        );
    }
}
