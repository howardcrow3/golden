//! Mine, yours and ours: owners on accounts, lines and split parts.
use chrono::NaiveDate;
use fin_core::Money;
use fin_db::ledger::{AccountId, NewTxn};
use fin_db::owners::Owner;
use fin_db::Db;

fn row(acct: AccountId, day: &str, cents: i64, payee: &str) -> NewTxn {
    NewTxn {
        account: acct,
        day: day.parse().unwrap(),
        amount: Money::from_cents(cents),
        payee: payee.into(),
        memo: String::new(),
        category: Some("Groceries".into()),
        stream: None,
    }
}

fn ids(db: &Db) -> Vec<i64> {
    let from = NaiveDate::from_ymd_opt(2000, 1, 1).unwrap();
    let to = NaiveDate::from_ymd_opt(2100, 1, 1).unwrap();
    let mut t: Vec<_> = db.txns_between(from, to).unwrap();
    t.sort_by_key(|t| t.id);
    t.into_iter().map(|t| t.id).collect()
}

#[test]
fn accounts_are_joint_until_given_an_owner() {
    let mut db = Db::open_in_memory().unwrap();
    let a = db
        .add_account("Joint checking", "checking", None, None)
        .unwrap();
    let b = db.add_account("Ana's card", "credit", None, None).unwrap();
    db.import_batch(&[row(a, "2026-10-01", -100, "x")]).unwrap();
    assert_eq!(db.account_owners().unwrap()[&a.0], Owner::Joint);
    let ana = Owner::Person("p-ana".into());
    db.set_account_owner(b, &ana).unwrap();
    assert_eq!(db.account_owners().unwrap()[&b.0], ana);
    db.set_account_owner(b, &Owner::Joint).unwrap();
    assert_eq!(db.account_owners().unwrap()[&b.0], Owner::Joint);
    assert!(db.set_account_owner(AccountId(999), &ana).is_err());
}

#[test]
fn a_line_can_have_its_own_owner_and_go_back_to_following_its_account() {
    let mut db = Db::open_in_memory().unwrap();
    let a = db.add_account("Checking", "checking", None, None).unwrap();
    db.import_batch(&[
        row(a, "2026-10-01", -100, "x"),
        row(a, "2026-10-02", -200, "y"),
    ])
    .unwrap();
    let t = ids(&db);
    assert!(db.txn_owners().unwrap().is_empty());
    let ben = Owner::Person("p-ben".into());
    db.set_txn_owner(t[0], Some(&ben)).unwrap();
    db.set_txn_owner(t[1], Some(&Owner::Joint)).unwrap();
    let o = db.txn_owners().unwrap();
    assert_eq!(o[&t[0]], ben);
    assert_eq!(o[&t[1]], Owner::Joint, "an explicit joint is kept");
    db.set_txn_owner(t[0], None).unwrap();
    assert!(!db.txn_owners().unwrap().contains_key(&t[0]));
    assert!(db.set_txn_owner(99_999, Some(&ben)).is_err());
}

#[test]
fn split_parts_carry_owners_in_order_until_the_split_is_saved_again() {
    let mut db = Db::open_in_memory().unwrap();
    let a = db.add_account("Checking", "checking", None, None).unwrap();
    db.import_batch(&[row(a, "2026-10-01", -300, "Costco")])
        .unwrap();
    let t = ids(&db)[0];
    db.set_splits(t, &[("Groceries".into(), -200), ("Clothing".into(), -100)])
        .unwrap();
    assert!(db.split_owners().unwrap().is_empty());
    let ana = Owner::Person("p-ana".into());
    db.set_split_owners(t, &[None, Some(ana.clone())]).unwrap();
    assert_eq!(
        db.split_owners().unwrap()[&t],
        vec![None, Some(ana.clone())]
    );
    assert!(
        db.set_split_owners(t, &[Some(ana)]).is_err(),
        "one owner per part"
    );
    db.set_splits(t, &[("Groceries".into(), -300)]).unwrap();
    assert!(db.split_owners().unwrap().is_empty());
}
