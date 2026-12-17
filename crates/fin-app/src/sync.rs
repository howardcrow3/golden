//! Couples sync, the merge step: this computer's noted changes become operations stamped with
//! the household clock, and a partner's operations are applied field by field. The newest edit
//! to a field wins, a delete wins over older edits, and a newer edit that replaces a value its
//! maker hadn't seen is kept as a conflict either partner can switch back. The rules
//! are the ones `fin_sync::Replica` defines and is tested against.
//!
//! Derived data (transfer pairs, refunds) is worked out again on this computer after applying,
//! never received. Nothing here touches files or the network: the transport hands operations
//! in and out.
use crate::sync_privacy::Planned;
use crate::App;
use fin_sync::settings::{diff, flatten, rebuild, Shape};
use fin_sync::{Clock, Hlc, Op, OpKind, SCHEMA};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Tables applied in this order, so a line's account exists before the line, and a receipt's
/// line before the receipt.
const TABLES: [&str; 4] = ["account", "txn", "document", "setting"];

const MAP: Shape = Shape::Map { lists: &[] };

/// Settings shared with a partner, and how each merges. Everything else (licence, trial, AI and
/// assistant choices, folders, backups, this computer's sync state) stays on this computer.
pub const INCLUDED_SETTINGS: &[(&str, Shape)] = &[
    (
        "household",
        Shape::Map {
            lists: &[("people", "id")],
        },
    ),
    ("budgets", MAP),
    ("budgets.business", MAP),
    ("budgets.owners", MAP),
    ("budget.kinds", MAP),
    ("user_rules", Shape::List("contains")),
    ("split_rules", MAP),
    ("smart_rules", Shape::List("id")),
    ("side_rules", Shape::Whole),
    ("categories.hidden", Shape::Whole),
    ("categories.groups", MAP),
    ("categories.order", Shape::Whole),
    ("categories.aliases", MAP),
    ("goals", Shape::List("name")),
    ("debt_terms", MAP),
    ("scenarios", Shape::List("name")),
    ("watch_lists", Shape::List("name")),
    ("investments.holdings", Shape::Whole),
    ("closed_months", Shape::Whole),
    ("cancel_marks", Shape::Whole),
    ("account_groups", MAP),
    ("spending.needs", MAP),
    ("biller_names", MAP),
    ("schedule_c_map", MAP),
    ("business_enabled", Shape::Whole),
    ("prior_year_tax", Shape::Whole),
    ("estimated_payments", Shape::Whole),
    ("withholding", Shape::Whole),
    ("option_grants", Shape::Whole),
    ("refine.kept", Shape::Whole),
];

fn shape_of(key: &str) -> Option<Shape> {
    INCLUDED_SETTINGS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, s)| *s)
}

/// A setting's stored text as fields. Text that isn't JSON of the expected kind travels whole,
/// exactly as stored.
fn setting_fields(raw: Option<&str>, shape: Shape) -> std::collections::BTreeMap<String, Value> {
    let Some(raw) = raw else {
        return Default::default();
    };
    let parsed: Option<Value> = serde_json::from_str(raw).ok();
    let fits = matches!(
        (shape, &parsed),
        (Shape::Map { .. }, Some(Value::Object(_))) | (Shape::List(_), Some(Value::Array(_)))
    );
    let f = if fits {
        flatten(parsed.as_ref().expect("fits"), shape)
    } else {
        Default::default()
    };
    if f.is_empty() || f.contains_key("") {
        return std::collections::BTreeMap::from([(String::new(), Value::String(raw.to_string()))]);
    }
    f
}

/// The text to store from the merged fields.
fn setting_text(local: Option<&str>, fields: &Map<String, Value>, shape: Shape) -> Option<String> {
    if let Some(whole) = fields.get("") {
        return match whole {
            Value::Null => None,
            Value::String(s) => Some(s.clone()),
            other => Some(other.to_string()),
        };
    }
    let local: Option<Value> = local.and_then(|l| serde_json::from_str(l).ok());
    let v = rebuild(local.as_ref(), fields, shape);
    let empty = match &v {
        Value::Object(m) => m.is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Null => true,
        _ => false,
    };
    if empty && local.is_none() {
        return None;
    }
    Some(v.to_string())
}

/// What applying a partner's operations did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SyncReport {
    /// Operations that changed something here.
    pub applied: usize,
    /// Older than what is already here, or already applied.
    pub ignored: usize,
    /// Newer edits that replaced a different value of this computer's: kept for review.
    pub conflicts: usize,
    /// Made by a newer Golden: not applied (this copy needs an update).
    pub too_new: usize,
    /// Rows that can't be made yet (a line whose account hasn't arrived).
    pub waiting: usize,
    /// Shared settings a partner's changes rewrote here.
    pub settings_changed: Vec<String>,
}

/// A conflict waiting for review: the field now shows `kept`; `lost` is the value it replaced.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncConflict {
    pub id: i64,
    pub table: String,
    pub gid: String,
    pub field: String,
    pub kept: Value,
    pub lost: Value,
}

fn hlc_text(h: &Hlc) -> String {
    serde_json::to_string(h).expect("clock serializes")
}

fn hlc_parse(s: Option<String>) -> Option<Hlc> {
    s.and_then(|t| serde_json::from_str(&t).ok())
}

fn new_device_id() -> String {
    let mut b = [0u8; 8];
    getrandom::getrandom(&mut b).expect("system randomness");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl App {
    /// This computer's id in the household (made once, kept in the "sync.device" setting).
    pub fn sync_device_id(&self) -> Result<String, String> {
        let v = self
            .db
            .set_setting_if_absent("sync.device", &new_device_id())
            .map_err(|e| e.to_string())?;
        Ok(v)
    }

    fn sync_clock(&self) -> Result<Clock, String> {
        let dev = self.sync_device_id()?;
        let saved = self
            .db
            .get_setting("sync.clock")
            .map_err(|e| e.to_string())?
            .and_then(|s| serde_json::from_str::<Clock>(&s).ok())
            .filter(|c| c.last.dev == dev);
        Ok(saved.unwrap_or_else(|| Clock::new(&dev)))
    }

    fn save_sync_clock(&self, c: &Clock) -> Result<(), String> {
        self.db
            .set_setting(
                "sync.clock",
                &serde_json::to_string(c).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())
    }

    /// Turn change capture on or off. On, every later edit is noted for the partner's copy.
    pub fn set_sync_capture(&self, on: bool) -> Result<(), String> {
        let keys: Vec<&str> = INCLUDED_SETTINGS.iter().map(|(k, _)| *k).collect();
        self.db
            .set_sync_setting_keys(&keys)
            .map_err(|e| e.to_string())?;
        self.db.set_sync_enabled(on).map_err(|e| e.to_string())
    }

    /// Take this computer's noted changes as operations for the partner's copy, stamping each
    /// with the household clock and remembering it as the newest change to its field.
    pub fn sync_outgoing(&self, wall_ms: u64) -> Result<Vec<Op>, String> {
        let db = &self.db;
        let (setting_keys, upto) = db.sync_changed_settings().map_err(|e| e.to_string())?;
        let changes = db.sync_changes().map_err(|e| e.to_string())?;
        if upto == 0 {
            return Ok(Vec::new());
        }
        let mut clock = self.sync_clock()?;
        let mut ops = Vec::new();
        for key in &setting_keys {
            let Some(shape) = shape_of(key) else { continue };
            let raw = db.get_setting(key).map_err(|e| e.to_string())?;
            let current = setting_fields(raw.as_deref(), shape);
            let known = db
                .sync_field_values("setting", key)
                .map_err(|e| e.to_string())?;
            for (field, value) in diff(&current, &known) {
                let at = clock.tick(wall_ms);
                let base = hlc_parse(
                    db.sync_field_at("setting", key, &field)
                        .map_err(|e| e.to_string())?,
                );
                db.set_sync_field("setting", key, &field, &hlc_text(&at), &value)
                    .map_err(|e| e.to_string())?;
                ops.push(Op::set("setting", key, &field, value, at).after(base));
            }
        }
        for p in self.sync_plan(&changes)? {
            let at = clock.tick(wall_ms);
            match p {
                Planned::Delete(table, gid) => {
                    db.set_sync_tomb(&table, &gid, &hlc_text(&at))
                        .map_err(|e| e.to_string())?;
                    ops.push(Op::delete(&table, &gid, at));
                }
                Planned::Set(table, gid, field, value) => {
                    let base = hlc_parse(
                        db.sync_field_at(&table, &gid, &field)
                            .map_err(|e| e.to_string())?,
                    );
                    db.set_sync_field(&table, &gid, &field, &hlc_text(&at), &value)
                        .map_err(|e| e.to_string())?;
                    ops.push(Op::set(&table, &gid, &field, value, at).after(base));
                }
            }
        }
        db.clear_sync_changes(upto).map_err(|e| e.to_string())?;
        self.save_sync_clock(&clock)?;
        Ok(ops)
    }

    /// One sync round: first this computer's own changes go out (so they compete fairly with
    /// the partner's), then the partner's operations are applied.
    pub fn sync_round(
        &mut self,
        incoming: &[Op],
        wall_ms: u64,
    ) -> Result<(Vec<Op>, SyncReport), String> {
        let out = self.sync_outgoing(wall_ms)?;
        let report = self.sync_apply(incoming, wall_ms)?;
        Ok((out, report))
    }

    pub(crate) fn sync_apply(
        &mut self,
        incoming: &[Op],
        wall_ms: u64,
    ) -> Result<SyncReport, String> {
        let db = &self.db;
        let mut clock = self.sync_clock()?;
        let mut report = SyncReport::default();
        let mut ops: Vec<&Op> = incoming.iter().collect();
        ops.sort_by(|a, b| a.at.cmp(&b.at));
        // Fields to write per row; a row with no entry here but touched by a delete is checked too.
        let mut touched: BTreeMap<(usize, String, String), BTreeSet<String>> = BTreeMap::new();
        let e = |e: fin_db::DbError| e.to_string();

        for op in ops {
            if op.schema > SCHEMA {
                report.too_new += 1;
                continue;
            }
            let Some(order) = TABLES.iter().position(|t| *t == op.table) else {
                report.ignored += 1;
                continue;
            };
            clock.observe(&op.at, wall_ms);
            let key = (order, op.table.clone(), op.gid.clone());
            if op.table == "setting" && (op.kind == OpKind::Delete || shape_of(&op.gid).is_none()) {
                report.ignored += 1;
                continue;
            }
            match op.kind {
                OpKind::Delete => {
                    let tomb = hlc_parse(db.sync_tomb(&op.table, &op.gid).map_err(e)?);
                    if tomb.is_some_and(|t| t >= op.at) {
                        report.ignored += 1;
                        continue;
                    }
                    db.set_sync_tomb(&op.table, &op.gid, &hlc_text(&op.at))
                        .map_err(e)?;
                    touched.entry(key).or_default();
                    report.applied += 1;
                }
                OpKind::Set => {
                    let prev =
                        hlc_parse(db.sync_field_at(&op.table, &op.gid, &op.field).map_err(e)?);
                    if prev.as_ref().is_some_and(|p| *p >= op.at) {
                        report.ignored += 1;
                        continue;
                    }
                    if let Some(p) = &prev {
                        let before = db
                            .sync_field_values(&op.table, &op.gid)
                            .map_err(e)?
                            .remove(&op.field)
                            .unwrap_or(Value::Null);
                        let live = op.table == "setting"
                            || db.id_of_gid(&op.table, &op.gid).map_err(e)?.is_some();
                        if op.base.as_ref() != Some(p)
                            && p.dev != op.at.dev
                            && before != op.value
                            && live
                        {
                            db.add_sync_conflict(
                                &op.table,
                                &op.gid,
                                &op.field,
                                &op.value,
                                &before,
                                &hlc_text(p),
                                &hlc_text(&op.at),
                            )
                            .map_err(e)?;
                            report.conflicts += 1;
                        }
                    }
                    db.set_sync_field(&op.table, &op.gid, &op.field, &hlc_text(&op.at), &op.value)
                        .map_err(e)?;
                    touched.entry(key).or_default().insert(op.field.clone());
                    report.applied += 1;
                }
            }
        }

        // Rows described earlier that couldn't be made then get another try.
        for (order, t) in TABLES.iter().enumerate().take(3) {
            for gid in db.sync_missing_rows(t).map_err(e)? {
                touched.entry((order, t.to_string(), gid)).or_default();
            }
        }

        db.set_sync_applying(true).map_err(e)?;
        db.set_history_actor(Some("partner")).map_err(e)?;
        let result = self.sync_write_rows(&touched, &mut report);
        let _ = db.set_history_actor(None);
        let derived = result.and_then(|_| {
            // Worked out here from the merged lines, so both computers agree without sending it.
            self.mark_refunds()?;
            self.mark_transfers()?;
            Ok(())
        });
        db.set_sync_applying(false).map_err(e)?;
        derived?;
        self.save_sync_clock(&clock)?;
        if report
            .settings_changed
            .iter()
            .any(|k| k == "user_rules" || k == "categories.aliases")
        {
            self.rules = fin_ledger::rules::RuleSet::starter();
            self.load_saved_rules();
            self.apply_category_aliases();
        }
        Ok(report)
    }

    /// Bring each touched row in line with the merged field values.
    fn sync_write_rows(
        &self,
        touched: &BTreeMap<(usize, String, String), BTreeSet<String>>,
        report: &mut SyncReport,
    ) -> Result<(), String> {
        let db = &self.db;
        let e = |e: fin_db::DbError| e.to_string();
        for ((_, table, gid), fields) in touched {
            let values: Map<String, Value> = db.sync_field_values(table, gid).map_err(e)?;
            if table == "setting" {
                let Some(shape) = shape_of(gid) else { continue };
                let local = db.get_setting(gid).map_err(e)?;
                let text = setting_text(local.as_deref(), &values, shape);
                if text != local {
                    db.sync_put_setting(gid, text.as_deref()).map_err(e)?;
                    report.settings_changed.push(gid.clone());
                }
                continue;
            }
            let newest = db
                .sync_row_ats(table, gid)
                .map_err(e)?
                .into_iter()
                .filter_map(|(_, at)| hlc_parse(Some(at)))
                .max();
            let tomb = hlc_parse(db.sync_tomb(table, gid).map_err(e)?);
            let alive = match (&newest, &tomb) {
                (None, _) => false,
                (Some(_), None) => true,
                (Some(n), Some(t)) => n > t,
            };
            let local = db.id_of_gid(table, gid).map_err(e)?;
            match (alive, local) {
                (true, None) => match db.sync_create(table, gid, &values).map_err(e)? {
                    Some(id) => {
                        for (f, v) in values.iter().filter(|(f, _)| f.as_str() != "visibility") {
                            db.sync_set(table, id, f, v).map_err(e)?;
                        }
                    }
                    None => report.waiting += 1,
                },
                (true, Some(id)) => {
                    for f in fields {
                        if let Some(v) = values.get(f) {
                            if self.sync_may_write(table, gid, Some(f))? {
                                db.sync_set(table, id, f, v).map_err(e)?;
                            }
                        }
                    }
                }
                (false, Some(id)) => {
                    if self.sync_may_write(table, gid, None)? {
                        db.sync_delete(table, id).map_err(e)?
                    }
                }
                (false, None) => {}
            }
        }
        Ok(())
    }

    /// Conflicts waiting for review.
    pub fn sync_conflicts(&self) -> Result<Vec<SyncConflict>, String> {
        Ok(self
            .db
            .sync_conflicts()
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(id, table, gid, field, kept, lost)| SyncConflict {
                id,
                table,
                gid,
                field,
                kept,
                lost,
            })
            .collect())
    }

    /// Settle a conflict: keep what is shown, or switch back to the replaced value (which then
    /// goes to the partner as a new edit).
    pub fn settle_sync_conflict(&self, id: i64, use_lost: bool) -> Result<(), String> {
        self.require_edit()?;
        let e = |e: fin_db::DbError| e.to_string();
        let c = self
            .sync_conflicts()?
            .into_iter()
            .find(|c| c.id == id)
            .ok_or("That conflict is already settled.")?;
        if use_lost {
            if let Some(row) = self.db.id_of_gid(&c.table, &c.gid).map_err(e)? {
                // Written as this computer's own edit, so capture sends it on.
                self.db
                    .sync_set(&c.table, row, &c.field, &c.lost)
                    .map_err(e)?;
            }
        }
        self.db.settle_sync_conflict(id).map_err(e)
    }

    /// Checks that must hold after every merge. Returns what is wrong, in words (empty when
    /// all is well).
    pub fn sync_invariants(&self) -> Result<Vec<String>, String> {
        let mut out = Vec::new();
        for id in self.db.unbalanced_splits().map_err(|e| e.to_string())? {
            out.push(format!(
                "Line {id}: split parts don't add up to the amount."
            ));
        }
        Ok(out)
    }
}
