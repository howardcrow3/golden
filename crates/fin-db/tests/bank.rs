use chrono::NaiveDate;
use fin_core::Money;
use fin_db::bank::BankTxn;
use fin_db::ledger::NewTxn;
use fin_db::Db;

fn d(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

fn bank(
    id: &str,
    acct: fin_db::ledger::AccountId,
    day: &str,
    cents: i64,
    pending: bool,
) -> BankTxn {
    BankTxn {
        external_id: id.into(),
        account: acct,
        day: d(day),
        amount: Money::from_cents(cents),
        payee: "Shell".into(),
        memo: String::new(),
        pending,
        replaces: None,
        category: None,
        item: String::new(),
    }
}

fn setup() -> (Db, fin_db::ledger::AccountId) {
    let db = Db::open_in_memory().unwrap();
    let a = db.add_account("Checking", "checking", None, None).unwrap();
    (db, a)
}

#[test]
fn new_lines_are_added_and_resyncing_updates_not_duplicates() {
    let (mut db, a) = setup();
    let s = db
        .apply_bank_changes(&[bank("t1", a, "2026-11-02", -1250, true)], &[])
        .unwrap();
    assert_eq!((s.added, s.updated), (1, 0));
    let s = db
        .apply_bank_changes(&[bank("t1", a, "2026-11-03", -1260, false)], &[])
        .unwrap();
    assert_eq!((s.added, s.updated), (0, 1));
    assert_eq!(db.txn_count().unwrap(), 1);
    let t = &db.txns_between(d("2026-11-01"), d("2026-11-30")).unwrap()[0];
    assert_eq!(t.amount.cents(), -1260);
    assert_eq!(t.day, d("2026-11-03"));
}

#[test]
fn an_update_keeps_the_category_the_person_chose() {
    let (mut db, a) = setup();
    let mut t = bank("t1", a, "2026-11-02", -500, false);
    t.category = Some("Fuel".into());
    db.apply_bank_changes(&[t.clone()], &[]).unwrap();
    let id = db.txns_between(d("2026-11-01"), d("2026-11-30")).unwrap()[0].id;
    db.set_txn_category(id, Some("Gas")).unwrap();
    t.category = Some("Fuel".into());
    db.apply_bank_changes(&[t], &[]).unwrap();
    let got = db.get_txn(id).unwrap();
    assert_eq!(got.category.as_deref(), Some("Gas"));
}

#[test]
fn removed_lines_are_deleted_and_unknown_ids_ignored() {
    let (mut db, a) = setup();
    db.apply_bank_changes(&[bank("t1", a, "2026-11-02", -500, true)], &[])
        .unwrap();
    let s = db
        .apply_bank_changes(&[], &["t1".into(), "never".into()])
        .unwrap();
    assert_eq!(s.removed, 1);
    assert_eq!(db.txn_count().unwrap(), 0);
}

#[test]
fn account_links_round_trip_and_unlink_removes_synced_lines_only() {
    let (mut db, a) = setup();
    db.link_bank_account("bank-acc", "item-1", a).unwrap();
    assert_eq!(db.bank_account("bank-acc").unwrap(), Some(a));
    assert_eq!(db.bank_account("other").unwrap(), None);
    db.add_txn(&NewTxn {
        account: a,
        day: d("2026-10-01"),
        amount: Money::from_cents(-900),
        payee: "Statement line".into(),
        memo: String::new(),
        category: None,
        stream: None,
    })
    .unwrap();
    db.apply_bank_changes(&[bank("t1", a, "2026-11-02", -500, false)], &[])
        .unwrap();
    assert_eq!(db.unlink_bank_item("item-1").unwrap(), 1);
    assert_eq!(db.txn_count().unwrap(), 1);
    assert_eq!(db.bank_account("bank-acc").unwrap(), None);
}

#[test]
fn an_unlink_that_fails_part_way_changes_nothing() {
    let (mut db, a) = setup();
    db.link_bank_account("bank-acc", "item-1", a).unwrap();
    db.apply_bank_changes(&[bank("t1", a, "2026-11-02", -500, false)], &[])
        .unwrap();
    // Stand in for a failure (disk full, I/O error) after the synced lines are deleted.
    db.connection()
        .execute_batch(
            "CREATE TRIGGER fail_unlink BEFORE DELETE ON bank_account
             BEGIN SELECT RAISE(ABORT, 'disk full'); END;",
        )
        .unwrap();
    assert!(db.unlink_bank_item("item-1").is_err());
    // The bank's lines are still there while the bank is still linked.
    assert_eq!(db.txn_count().unwrap(), 1);
    assert_eq!(db.bank_account("bank-acc").unwrap(), Some(a));
}

#[test]
fn a_statement_replaces_the_bank_lines_it_covers() {
    let (mut db, a) = setup();
    db.apply_bank_changes(
        &[
            bank("t1", a, "2026-11-02", -1250, false),
            bank("t2", a, "2026-11-20", -999, true),
        ],
        &[],
    )
    .unwrap();
    // The statement posts the first one a day later and does not yet have the second.
    db.add_txn(&NewTxn {
        account: a,
        day: d("2026-11-03"),
        amount: Money::from_cents(-1250),
        payee: "SHELL OIL".into(),
        memo: String::new(),
        category: None,
        stream: None,
    })
    .unwrap();
    assert_eq!(db.reconcile_bank(a).unwrap(), 1);
    assert_eq!(db.txn_count().unwrap(), 2);
    // Running it again changes nothing.
    assert_eq!(db.reconcile_bank(a).unwrap(), 0);
}

#[test]
fn a_later_sync_does_not_bring_back_a_line_the_statement_covers() {
    let (mut db, a) = setup();
    db.apply_bank_changes(
        &[
            bank("t1", a, "2026-11-02", -1250, false),
            bank("p1", a, "2026-11-04", -700, true),
        ],
        &[],
    )
    .unwrap();
    for (day, cents) in [("2026-11-03", -1250), ("2026-11-05", -700)] {
        db.add_txn(&NewTxn {
            account: a,
            day: d(day),
            amount: Money::from_cents(cents),
            payee: "SHELL OIL".into(),
            memo: String::new(),
            category: None,
            stream: None,
        })
        .unwrap();
    }
    assert_eq!(db.reconcile_bank(a).unwrap(), 2);
    // The bank later reports t1 as modified, and the pending line as posted under a new id.
    let mut posted = bank("p1-posted", a, "2026-11-05", -700, false);
    posted.replaces = Some("p1".into());
    db.apply_bank_changes(&[bank("t1", a, "2026-11-02", -1250, false), posted], &[])
        .unwrap();
    // Only the two statement lines: nothing is counted twice.
    assert_eq!(db.txn_count().unwrap(), 2);
    assert_eq!(db.accounts().unwrap()[0].3, Money::from_cents(-1950));
}

#[test]
fn one_statement_line_covers_only_one_bank_line() {
    let (mut db, a) = setup();
    db.apply_bank_changes(
        &[
            bank("t1", a, "2026-11-02", -400, false),
            bank("t2", a, "2026-11-02", -400, false),
        ],
        &[],
    )
    .unwrap();
    db.add_txn(&NewTxn {
        account: a,
        day: d("2026-11-02"),
        amount: Money::from_cents(-400),
        payee: "Coffee".into(),
        memo: String::new(),
        category: None,
        stream: None,
    })
    .unwrap();
    assert_eq!(db.reconcile_bank(a).unwrap(), 1);
    assert_eq!(db.txn_count().unwrap(), 2);
}

#[test]
fn lines_too_far_apart_or_different_amounts_are_kept() {
    let (mut db, a) = setup();
    db.apply_bank_changes(&[bank("t1", a, "2026-11-02", -400, false)], &[])
        .unwrap();
    for (day, cents) in [("2026-11-09", -400), ("2026-11-02", -401)] {
        db.add_txn(&NewTxn {
            account: a,
            day: d(day),
            amount: Money::from_cents(cents),
            payee: "x".into(),
            memo: String::new(),
            category: None,
            stream: None,
        })
        .unwrap();
    }
    assert_eq!(db.reconcile_bank(a).unwrap(), 0);
    assert_eq!(db.txn_count().unwrap(), 3);
}

#[test]
fn erasing_personal_data_clears_bank_links() {
    let (mut db, a) = setup();
    db.link_bank_account("b", "i", a).unwrap();
    db.apply_bank_changes(&[bank("t1", a, "2026-11-02", -400, false)], &[])
        .unwrap();
    db.erase_personal_data(&[]).unwrap();
    assert_eq!(db.txn_count().unwrap(), 0);
    assert_eq!(db.bank_account("b").unwrap(), None);
}

#[test]
fn a_posted_line_replaces_its_pending_one_and_keeps_the_chosen_category() {
    let (mut db, a) = setup();
    db.apply_bank_changes(&[bank("pend-1", a, "2026-11-02", -1250, true)], &[])
        .unwrap();
    let id = db.txns_between(d("2026-11-01"), d("2026-11-30")).unwrap()[0].id;
    db.set_txn_category(id, Some("Gas")).unwrap();
    let mut posted = bank("post-1", a, "2026-11-03", -1250, false);
    posted.replaces = Some("pend-1".into());
    let s = db
        .apply_bank_changes(&[posted], &["pend-1".into()])
        .unwrap();
    assert_eq!(s.added, 1);
    let rows = db.txns_between(d("2026-11-01"), d("2026-11-30")).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].category.as_deref(), Some("Gas"));
    assert_eq!(rows[0].day, d("2026-11-03"));
}

#[test]
fn lines_saved_before_connections_were_recorded_still_match_a_second_connection() {
    let (mut db, a) = setup();
    db.link_bank_account("pa1", "item-1", a).unwrap();
    db.apply_bank_changes(&[bank("t1", a, "2026-11-02", -1250, false)], &[])
        .unwrap();
    // Only one connection feeds the account, so the old line is known to be item-1's.
    assert_eq!(db.tag_bank_lines().unwrap(), 1);
    db.link_bank_account("pb1", "item-2", a).unwrap();
    let mut copy = bank("n1", a, "2026-11-02", -1250, false);
    copy.item = "item-2".into();
    let s = db.apply_bank_changes(&[copy], &[]).unwrap();
    assert_eq!((s.added, s.updated), (0, 1));
    assert_eq!(db.txn_count().unwrap(), 1);
    // Unlinking the first connection keeps the line the second one now reports.
    db.unlink_bank_item("item-1").unwrap();
    assert_eq!(db.txn_count().unwrap(), 1);
}

#[test]
fn an_untraceable_old_line_is_never_taken_as_a_copy() {
    let (mut db, a) = setup();
    db.link_bank_account("pa1", "item-1", a).unwrap();
    db.link_bank_account("pb1", "item-2", a).unwrap();
    db.apply_bank_changes(&[bank("t1", a, "2026-11-02", -1250, false)], &[])
        .unwrap();
    assert_eq!(
        db.tag_bank_lines().unwrap(),
        0,
        "two connections: origin unknown"
    );
    let mut other = bank("n1", a, "2026-11-02", -1250, false);
    other.item = "item-2".into();
    db.apply_bank_changes(&[other], &[]).unwrap();
    assert_eq!(db.txn_count().unwrap(), 2);
}

fn statement_line(db: &mut Db, a: fin_db::ledger::AccountId, day: &str, cents: i64, payee: &str) {
    db.add_txn(&NewTxn {
        account: a,
        day: d(day),
        amount: Money::from_cents(cents),
        payee: payee.into(),
        memo: String::new(),
        category: None,
        stream: None,
    })
    .unwrap();
}

#[test]
fn a_pending_line_that_posted_with_a_tip_gives_way_to_the_statement() {
    let (mut db, a) = setup();
    let mut dinner = bank("p1", a, "2026-11-06", -4000, true);
    dinner.payee = "LUIGIS TRATTORIA".into();
    db.apply_bank_changes(&[dinner], &[]).unwrap();
    // The statement shows the bill once the tip went on.
    statement_line(&mut db, a, "2026-11-07", -4800, "LUIGIS TRATTORIA");
    assert_eq!(db.reconcile_bank(a).unwrap(), 1);
    assert_eq!(db.txn_count().unwrap(), 1);
}

#[test]
fn a_pending_line_is_not_matched_to_another_shop_or_a_much_bigger_charge() {
    let (mut db, a) = setup();
    let mut dinner = bank("p1", a, "2026-11-06", -4000, true);
    dinner.payee = "LUIGIS TRATTORIA".into();
    let mut posted = bank("t2", a, "2026-11-06", -4000, false);
    posted.payee = "CORNER CAFE".into();
    db.apply_bank_changes(&[dinner, posted], &[]).unwrap();
    statement_line(&mut db, a, "2026-11-07", -4800, "OTHER BISTRO");
    statement_line(&mut db, a, "2026-11-07", -9000, "LUIGIS TRATTORIA");
    // A posted line must match the amount exactly, so the cafe's $48-vs-$40 is not a tip.
    statement_line(&mut db, a, "2026-11-07", -4800, "CORNER CAFE");
    assert_eq!(db.reconcile_bank(a).unwrap(), 0);
}
