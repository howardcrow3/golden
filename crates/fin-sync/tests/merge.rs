use fin_sync::{Applied, Hlc, Op, Replica, SCHEMA};
use proptest::prelude::*;
use serde_json::json;

fn at(ms: u64, dev: &str) -> Hlc {
    Hlc {
        ms,
        n: 0,
        dev: dev.into(),
    }
}

#[test]
fn the_later_edit_wins_and_the_loser_is_kept() {
    let mut r = Replica::new();
    r.apply(&Op::set(
        "txn",
        "t1",
        "category",
        json!("Groceries"),
        at(1, "a"),
    ));
    let got = r.apply(&Op::set(
        "txn",
        "t1",
        "category",
        json!("Household"),
        at(2, "b"),
    ));
    assert_eq!(
        got,
        Applied::Conflict {
            kept: json!("Household"),
            lost: json!("Groceries"),
            lost_at: at(1, "a")
        }
    );
    // The older one arriving late changes nothing.
    assert_eq!(
        r.apply(&Op::set(
            "txn",
            "t1",
            "category",
            json!("Groceries"),
            at(1, "a")
        )),
        Applied::Ignored
    );
    assert_eq!(r.row("txn", "t1").unwrap()["category"], json!("Household"));
}

#[test]
fn an_edit_made_after_seeing_the_value_is_not_a_conflict() {
    let mut r = Replica::new();
    r.apply(&Op::set("txn", "t1", "note", json!(""), at(1, "a")));
    let got =
        r.apply(&Op::set("txn", "t1", "note", json!("trip"), at(2, "b")).after(Some(at(1, "a"))));
    assert_eq!(
        got,
        Applied::Changed {
            before: Some(json!(""))
        }
    );
}

#[test]
fn edits_to_different_fields_are_both_kept() {
    let mut r = Replica::new();
    r.apply(&Op::set(
        "txn",
        "t1",
        "category",
        json!("Dining"),
        at(5, "a"),
    ));
    r.apply(&Op::set("txn", "t1", "note", json!("birthday"), at(3, "b")));
    let row = r.row("txn", "t1").unwrap();
    assert_eq!(row["category"], json!("Dining"));
    assert_eq!(row["note"], json!("birthday"));
}

#[test]
fn a_delete_wins_unless_an_edit_is_newer() {
    let mut r = Replica::new();
    r.apply(&Op::set("txn", "t1", "note", json!("x"), at(1, "a")));
    r.apply(&Op::delete("txn", "t1", at(3, "b")));
    // An older edit arriving later can't bring it back.
    r.apply(&Op::set("txn", "t1", "note", json!("y"), at(2, "a")));
    assert!(r.row("txn", "t1").is_none());
    // A newer edit does.
    r.apply(&Op::set("txn", "t1", "note", json!("z"), at(4, "a")));
    assert_eq!(r.row("txn", "t1").unwrap()["note"], json!("z"));
}

#[test]
fn operations_from_a_newer_golden_are_held_back() {
    let mut r = Replica::new();
    let mut op = Op::set("txn", "t1", "note", json!("x"), at(1, "a"));
    op.schema = SCHEMA + 1;
    assert_eq!(r.apply(&op), Applied::TooNew);
    assert!(r.live().is_empty());
}

#[test]
fn an_op_round_trips_as_json() {
    let op = Op::set(
        "txn",
        "d:a:1|2026-11-02|-1250|Shell|#0",
        "category",
        json!("Fuel"),
        at(7, "dev1"),
    );
    let back: Op = serde_json::from_str(&serde_json::to_string(&op).unwrap()).unwrap();
    assert_eq!(back, op);
}

fn arb_op() -> impl Strategy<Value = Op> {
    let gid = prop::sample::select(vec!["t1", "t2", "t3"]);
    let field = prop::sample::select(vec!["category", "note", "owner"]);
    let dev = prop::sample::select(vec!["a", "b"]);
    let value = prop::sample::select(vec!["x", "y", "z"]);
    (
        gid,
        field,
        dev,
        value,
        0u64..20,
        0u32..3,
        prop::bool::weighted(0.15),
    )
        .prop_map(|(g, f, d, v, ms, n, del)| {
            let at = Hlc {
                ms,
                n,
                dev: d.into(),
            };
            if del {
                Op::delete("txn", g, at)
            } else {
                Op::set("txn", g, f, json!(v), at)
            }
        })
}

proptest! {
    /// Two devices that receive the same operations in different orders, some twice, agree.
    #[test]
    fn replicas_converge_whatever_the_order(ops in prop::collection::vec(arb_op(), 0..40), seed in any::<u64>()) {
        // Make clocks unique per device, as real ones are.
        let mut ops = ops;
        let mut seen = std::collections::HashSet::new();
        ops.retain(|o| seen.insert((o.at.clone(), o.gid.clone(), o.field.clone(), o.kind.clone())));
        let mut a = Replica::new();
        for o in &ops { a.apply(o); }
        let mut shuffled = ops.clone();
        // A cheap deterministic shuffle, plus every third op delivered twice.
        let len = shuffled.len().max(1);
        for i in 0..shuffled.len() {
            let j = (seed as usize).wrapping_mul(i + 7).wrapping_add(i * 31) % len;
            shuffled.swap(i, j);
        }
        let dupes: Vec<Op> = shuffled.iter().step_by(3).cloned().collect();
        shuffled.extend(dupes);
        let mut b = Replica::new();
        for o in &shuffled { b.apply(o); }
        prop_assert_eq!(a.live(), b.live());
    }
}
