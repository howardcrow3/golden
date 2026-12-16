//! Two copies of Golden passing operations back and forth end up with the same lines.
use fin_app::App;
use fin_sync::Op;

const CSV: &[u8] = b"Date,Description,Amount\n11/02/2026,SHELL,-12.50\n11/03/2026,GIFT SHOP,-40.00\n11/04/2026,PAYCHECK,2000.00\n";

fn partner() -> App {
    let a = App::in_memory().unwrap();
    a.set_sync_capture(true).unwrap();
    a
}

/// Exchange operations until neither side has anything new to send.
fn sync(a: &mut App, b: &mut App, t: &mut u64) {
    let mut to_b: Vec<Op> = Vec::new();
    for _ in 0..4 {
        *t += 10;
        let (out_a, _) = a.sync_round(&[], *t).unwrap();
        to_b.extend(out_a);
        let (out_b, _) = b.sync_round(&to_b, *t).unwrap();
        to_b.clear();
        let (more_a, _) = a.sync_round(&out_b, *t).unwrap();
        to_b.extend(more_a);
        if to_b.is_empty() && out_b.is_empty() {
            return;
        }
    }
}

/// What both partners must agree on: each line's amount, day, payee, category, note.
fn view(a: &App) -> Vec<(String, i64, String, Option<String>, String)> {
    let mut v: Vec<_> = a
        .transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .into_iter()
        .map(|t| (t.day, t.amount_cents, t.payee, t.category, t.note))
        .collect();
    v.sort();
    v
}

fn find(a: &App, payee: &str) -> i64 {
    a.transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .into_iter()
        .find(|t| t.payee.contains(payee))
        .unwrap()
        .id
}

#[test]
fn lines_imported_on_one_computer_appear_on_the_other() {
    let mut a = partner();
    let mut b = partner();
    a.import_statement(CSV, "Joint", "checking").unwrap();
    let mut t = 1_000;
    sync(&mut a, &mut b, &mut t);
    assert_eq!(view(&a).len(), 3);
    assert_eq!(view(&a), view(&b));
    assert_eq!(b.accounts().unwrap()[0].name, "Joint");
    assert_eq!(
        a.accounts().unwrap()[0].balance_cents,
        b.accounts().unwrap()[0].balance_cents
    );
    assert!(b.sync_invariants().unwrap().is_empty());
}

#[test]
fn both_partners_importing_the_same_statement_counts_each_line_once() {
    let mut a = partner();
    let mut b = partner();
    a.import_statement(CSV, "Joint", "checking").unwrap();
    let mut t = 1_000;
    sync(&mut a, &mut b, &mut t);
    let r = b.import_statement(CSV, "Joint", "checking").unwrap();
    assert_eq!(r.added, 0, "the partner's lines are already here");
    sync(&mut a, &mut b, &mut t);
    assert_eq!(view(&a).len(), 3);
    assert_eq!(view(&b).len(), 3);
}

#[test]
fn edits_on_both_sides_merge_field_by_field() {
    let mut a = partner();
    let mut b = partner();
    a.import_statement(CSV, "Joint", "checking").unwrap();
    let mut t = 1_000;
    sync(&mut a, &mut b, &mut t);
    let shell_a = find(&a, "SHELL");
    let shell_b = find(&b, "SHELL");
    a.set_category(shell_a, "Fuel", false).unwrap();
    b.set_note_tags(shell_b, "road trip", "").unwrap();
    sync(&mut a, &mut b, &mut t);
    assert_eq!(view(&a), view(&b));
    let row = view(&a)
        .into_iter()
        .find(|r| r.2.contains("SHELL"))
        .unwrap();
    assert_eq!(row.3.as_deref(), Some("Fuel"));
    assert_eq!(row.4, "road trip");
    assert!(
        a.sync_conflicts().unwrap().is_empty(),
        "{:?} / {:?}",
        a.sync_conflicts(),
        b.sync_conflicts()
    );
}

#[test]
fn the_newer_edit_wins_and_the_replaced_value_is_kept_for_review() {
    let mut a = partner();
    let mut b = partner();
    a.import_statement(CSV, "Joint", "checking").unwrap();
    let mut t = 1_000;
    sync(&mut a, &mut b, &mut t);
    let gift_a = find(&a, "GIFT");
    let gift_b = find(&b, "GIFT");
    a.set_category(gift_a, "Gifts", false).unwrap();
    a.sync_outgoing(5_000).unwrap();
    b.set_category(gift_b, "Shopping", false).unwrap();
    // B's edit is stamped later, so it wins on both computers.
    let out_b = b.sync_outgoing(6_000).unwrap();
    let (out_a, ra) = a.sync_round(&out_b, 6_000).unwrap();
    assert!(out_a.is_empty());
    assert_eq!(ra.conflicts, 1);
    let mut t2 = 7_000;
    // A's older edit reaches B and is ignored there.
    sync(&mut a, &mut b, &mut t2);
    let cat = |x: &App| {
        view(x)
            .into_iter()
            .find(|r| r.2.contains("GIFT"))
            .unwrap()
            .3
    };
    assert_eq!(cat(&a).as_deref(), Some("Shopping"));
    assert_eq!(cat(&b).as_deref(), Some("Shopping"));
    let c = a.sync_conflicts().unwrap();
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].lost, serde_json::json!("Gifts"));
    // Switching back sends A's value on as a new edit.
    a.settle_sync_conflict(c[0].id, true).unwrap();
    sync(&mut a, &mut b, &mut t2);
    assert_eq!(cat(&a).as_deref(), Some("Gifts"));
    assert_eq!(cat(&b).as_deref(), Some("Gifts"));
    assert!(a.sync_conflicts().unwrap().is_empty());
}

#[test]
fn a_delete_reaches_the_partner_and_a_stale_edit_cannot_bring_the_line_back() {
    let mut a = partner();
    let mut b = partner();
    a.import_statement(CSV, "Joint", "checking").unwrap();
    let mut t = 1_000;
    sync(&mut a, &mut b, &mut t);
    let shell_b = find(&b, "SHELL");
    b.set_note_tags(shell_b, "old note", "").unwrap();
    let stale = b.sync_outgoing(2_000).unwrap();
    let shell_a = find(&a, "SHELL");
    a.delete_transactions(&[shell_a]).unwrap();
    let del = a.sync_outgoing(3_000).unwrap();
    b.sync_round(&del, 3_000).unwrap();
    assert_eq!(view(&b).len(), 2);
    // The note made before the delete arrives late: the line stays deleted.
    a.sync_round(&stale, 3_100).unwrap();
    assert_eq!(view(&a).len(), 2);
    sync(&mut a, &mut b, &mut t);
    assert_eq!(view(&a), view(&b));
}

#[test]
fn applying_the_same_operations_twice_changes_nothing() {
    let mut a = partner();
    let mut b = partner();
    a.import_statement(CSV, "Joint", "checking").unwrap();
    let ops = a.sync_outgoing(1_000).unwrap();
    let (_, r1) = b.sync_round(&ops, 1_000).unwrap();
    let before = view(&b);
    let (out, r2) = b.sync_round(&ops, 1_100).unwrap();
    assert!(r1.applied > 0);
    assert_eq!(r2.applied, 0);
    assert!(out.is_empty(), "applied changes are not sent back");
    assert_eq!(view(&b), before);
}

#[test]
fn operations_from_a_newer_golden_are_held_back() {
    let mut b = partner();
    let mut op = Op::set(
        "account",
        "a:ff",
        "name",
        serde_json::json!("Future"),
        fin_sync::Hlc {
            ms: 1,
            n: 0,
            dev: "x".into(),
        },
    );
    op.schema = fin_sync::SCHEMA + 1;
    let (_, r) = b.sync_round(&[op], 1_000).unwrap();
    assert_eq!(r.too_new, 1);
    assert!(b.accounts().unwrap().is_empty());
}

#[test]
fn a_line_waits_until_its_account_arrives() {
    let mut a = partner();
    let mut b = partner();
    a.import_statement(CSV, "Joint", "checking").unwrap();
    let ops = a.sync_outgoing(1_000).unwrap();
    let (acct, lines): (Vec<Op>, Vec<Op>) = ops.into_iter().partition(|o| o.table == "account");
    let (_, r) = b.sync_round(&lines, 1_000).unwrap();
    assert_eq!(r.waiting, 3);
    assert!(view(&b).is_empty());
    b.sync_round(&acct, 1_100).unwrap();
    assert_eq!(view(&b), view(&a));
}
