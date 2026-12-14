//! A transaction entered by hand and the same one arriving from a statement or a bank link
//! become one row, so it is never counted twice.
use chrono::NaiveDate;
use fin_core::Money;
use fin_db::bank::BankTxn;
use fin_db::ledger::{AccountId, NewTxn};
use fin_db::Db;

fn d(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

fn row(acct: AccountId, day: &str, cents: i64, payee: &str) -> NewTxn {
    NewTxn {
        account: acct,
        day: d(day),
        amount: Money::from_cents(cents),
        payee: payee.into(),
        memo: String::new(),
        category: None,
        stream: None,
    }
}

fn setup() -> (Db, AccountId) {
    let db = Db::open_in_memory().unwrap();
    let a = db.add_account("Checking", "checking", None, None).unwrap();
    (db, a)
}

fn all(db: &Db) -> Vec<fin_db::ledger::Txn> {
    db.txns_between(d("2000-01-01"), d("2100-01-01")).unwrap()
}

#[test]
fn a_statement_line_takes_over_the_hand_entered_row_and_keeps_its_category() {
    let (mut db, a) = setup();
    let mut mine = row(a, "2026-11-28", -14_237, "Electric bill");
    mine.category = Some("Utilities".into());
    let id = db.add_manual_txn(&mine).unwrap();
    assert!(db.is_manual(id).unwrap());
    let s = db
        .import_batch(&[
            row(a, "2026-12-01", -14_237, "PUGET SOUND ENERGY WEB PMT"),
            row(a, "2026-12-01", -400, "CAFE"),
        ])
        .unwrap();
    assert_eq!((s.added, s.skipped), (1, 1));
    let rows = all(&db);
    assert_eq!(rows.len(), 2);
    let merged = db.get_txn(id).unwrap();
    assert_eq!(merged.payee, "PUGET SOUND ENERGY WEB PMT");
    assert_eq!(merged.day, d("2026-12-01"));
    assert_eq!(merged.category.as_deref(), Some("Utilities"));
    assert!(!db.is_manual(id).unwrap());
    // Importing the same statement again still adds nothing.
    let again = db
        .import_batch(&[row(a, "2026-12-01", -14_237, "PUGET SOUND ENERGY WEB PMT")])
        .unwrap();
    assert_eq!(again.added, 0);
    assert_eq!(all(&db).len(), 2);
}

#[test]
fn a_bank_link_line_takes_over_the_hand_entered_row() {
    let (mut db, a) = setup();
    let id = db
        .add_manual_txn(&row(a, "2026-11-02", -1_250, "gas"))
        .unwrap();
    let s = db
        .apply_bank_changes(
            &[BankTxn {
                external_id: "t1".into(),
                account: a,
                day: d("2026-11-04"),
                amount: Money::from_cents(-1_250),
                payee: "Shell".into(),
                memo: String::new(),
                pending: false,
                replaces: None,
                category: None,
                item: String::new(),
            }],
            &[],
        )
        .unwrap();
    assert_eq!((s.added, s.updated), (0, 1));
    let rows = all(&db);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, id);
    assert_eq!(rows[0].payee, "Shell");
    assert!(db.manual_ids().unwrap().is_empty());
}

#[test]
fn different_amounts_accounts_or_dates_far_apart_stay_separate() {
    let (mut db, a) = setup();
    let b = db.add_account("Savings", "savings", None, None).unwrap();
    db.add_manual_txn(&row(a, "2026-11-01", -1_000, "cash"))
        .unwrap();
    db.import_batch(&[
        row(a, "2026-11-01", -1_001, "X"),
        row(b, "2026-11-01", -1_000, "Y"),
        row(a, "2026-11-20", -1_000, "Z"),
    ])
    .unwrap();
    assert_eq!(all(&db).len(), 4);
    assert_eq!(db.manual_ids().unwrap().len(), 1);
}

#[test]
fn two_hand_entered_rows_are_each_taken_once() {
    let (mut db, a) = setup();
    db.add_manual_txn(&row(a, "2026-11-01", -500, "coffee"))
        .unwrap();
    db.add_manual_txn(&row(a, "2026-11-01", -500, "coffee"))
        .unwrap();
    let s = db
        .import_batch(&[
            row(a, "2026-11-02", -500, "CAFE"),
            row(a, "2026-11-02", -500, "CAFE"),
            row(a, "2026-11-02", -500, "CAFE"),
        ])
        .unwrap();
    assert_eq!((s.added, s.skipped), (1, 2));
    assert_eq!(all(&db).len(), 3);
}
