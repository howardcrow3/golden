//! Personal and business sides: Personal plus Business always equals All, to the cent.
use chrono::NaiveDate;
use fin_core::{Grain, Money, PeriodKey};
use fin_db::bank::BankTxn;
use fin_db::ledger::{AccountId, Metric, NewTxn};
use fin_db::sides::Side;
use fin_db::Db;

fn d(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

fn row(acct: AccountId, day: &str, cents: i64, payee: &str, cat: &str) -> NewTxn {
    NewTxn {
        account: acct,
        day: d(day),
        amount: Money::from_cents(cents),
        payee: payee.into(),
        memo: String::new(),
        category: Some(cat.into()),
        stream: None,
    }
}

fn bank(id: &str, acct: AccountId, day: &str, cents: i64, pending: bool) -> BankTxn {
    BankTxn {
        external_id: id.into(),
        account: acct,
        day: d(day),
        amount: Money::from_cents(cents),
        payee: "Office Depot".into(),
        memo: String::new(),
        pending,
        replaces: None,
        category: None,
        item: String::new(),
    }
}

/// A personal checking account and a business card, with a month of lines in each.
fn household() -> (Db, AccountId, AccountId) {
    let mut db = Db::open_in_memory().unwrap();
    let home = db.add_account("Checking", "checking", None, None).unwrap();
    let biz = db.add_account("Biz card", "credit", None, None).unwrap();
    db.set_account_side(biz, Side::Business).unwrap();
    db.import_batch(&[
        row(home, "2026-10-01", 500_000, "Acme Payroll", "Salary"),
        row(home, "2026-10-03", -150_000, "Landlord", "Rent"),
        row(home, "2026-10-09", -4_500, "Grocer", "Groceries"),
        // Owner contribution: money moved from personal to the business card.
        row(home, "2026-10-20", -30_000, "Biz card payment", "Transfer"),
        row(
            home,
            "2026-10-12",
            120_000,
            "Client invoice",
            "Business income",
        ),
    ])
    .unwrap();
    db.import_batch(&[
        row(biz, "2026-10-05", -9_900, "Adobe", "Software"),
        row(biz, "2026-10-07", -25_000, "Google Ads", "Advertising"),
        row(biz, "2026-10-20", 30_000, "Payment thank you", "Transfer"),
    ])
    .unwrap();
    (db, home, biz)
}

fn month(db: &Db, side: Option<Side>) -> (i64, i64) {
    let t = &db
        .side_totals(d("2026-10-01"), d("2026-10-31"), Grain::Month, side)
        .unwrap()[0];
    (t.income.cents(), t.spending.cents())
}

fn assert_sides_add_up(db: &Db) {
    let all = month(db, None);
    let p = month(db, Some(Side::Personal));
    let b = month(db, Some(Side::Business));
    assert_eq!(
        (p.0 + b.0, p.1 + b.1),
        all,
        "totals: {p:?} + {b:?} != {all:?}"
    );
    assert_eq!(
        db.totals(d("2026-10-01"), d("2026-10-31"), Grain::Month)
            .unwrap()[0]
            .income
            .cents(),
        all.0
    );
    let period = PeriodKey::containing(Grain::Month, d("2026-10-01"));
    for metric in [Metric::Spending, Metric::Income] {
        let sum = |side| -> i64 {
            db.side_category_totals(period, metric, side)
                .unwrap()
                .iter()
                .map(|(_, m)| m.cents())
                .sum()
        };
        assert_eq!(
            sum(Some(Side::Personal)) + sum(Some(Side::Business)),
            sum(None),
            "{metric:?}"
        );
    }
}

fn line_id(db: &Db, payee: &str) -> i64 {
    db.txns_between(d("2026-01-01"), d("2026-12-31"))
        .unwrap()
        .into_iter()
        .find(|t| t.payee == payee)
        .unwrap()
        .id
}

#[test]
fn everything_is_personal_until_an_account_is_moved() {
    let mut db = Db::open_in_memory().unwrap();
    let a = db.add_account("Checking", "checking", None, None).unwrap();
    db.import_batch(&[row(a, "2026-10-09", -4_500, "Grocer", "Groceries")])
        .unwrap();
    assert_eq!(db.account_sides().unwrap()[&a.0], Side::Personal);
    assert_eq!(month(&db, Some(Side::Personal)), month(&db, None));
    assert_eq!(month(&db, Some(Side::Business)), (0, 0));
}

#[test]
fn a_business_account_counts_on_the_business_side() {
    let (db, _, _) = household();
    assert_eq!(month(&db, Some(Side::Business)), (0, 34_900));
    assert_eq!(month(&db, Some(Side::Personal)), (620_000, 154_500));
    assert_sides_add_up(&db);
}

#[test]
fn moving_a_line_by_hand_wins_over_its_account_and_can_be_undone() {
    let (db, _, _) = household();
    let invoice = line_id(&db, "Client invoice");
    db.set_txn_side(invoice, Some(Side::Business)).unwrap();
    assert_eq!(db.txn_side(invoice).unwrap(), Side::Business);
    assert_eq!(month(&db, Some(Side::Business)), (120_000, 34_900));
    assert_sides_add_up(&db);
    // A personal lunch on the business card.
    let ads = line_id(&db, "Google Ads");
    db.set_txn_side(ads, Some(Side::Personal)).unwrap();
    assert_eq!(month(&db, Some(Side::Business)), (120_000, 9_900));
    assert_sides_add_up(&db);
    assert_eq!(db.txn_sides().unwrap().len(), 2);
    db.set_txn_side(ads, None).unwrap();
    assert_eq!(db.txn_side(ads).unwrap(), Side::Business);
    assert!(db.set_txn_side(999_999, None).is_err());
}

#[test]
fn owner_contributions_count_on_neither_side() {
    let (db, _, _) = household();
    // The $300 card payment and its $300 credit are transfers.
    let (_, biz_spend) = month(&db, Some(Side::Business));
    let (_, home_spend) = month(&db, Some(Side::Personal));
    assert_eq!(biz_spend + home_spend, 154_500 + 34_900);
}

#[test]
fn split_parts_follow_their_line_and_still_add_up() {
    let (db, home, _) = household();
    let grocer = line_id(&db, "Grocer");
    db.set_splits(
        grocer,
        &[
            ("Groceries".into(), -3_000),
            ("Office supplies".into(), -1_500),
        ],
    )
    .unwrap();
    assert_sides_add_up(&db);
    // Moving the split line moves every part that has no side of its own.
    db.set_txn_side(grocer, Some(Side::Business)).unwrap();
    assert_eq!(month(&db, Some(Side::Business)).1, 34_900 + 4_500);
    assert_sides_add_up(&db);
    let _ = home;
}

#[test]
fn refunds_and_netted_pairs_add_up_on_both_sides() {
    let (db, _, _) = household();
    let adobe = line_id(&db, "Adobe");
    let ads = line_id(&db, "Google Ads");
    db.set_netted(&[adobe], true).unwrap();
    db.set_refund(&[ads], true).unwrap();
    assert_sides_add_up(&db);
}

#[test]
fn a_statement_line_takes_the_side_of_the_bank_line_it_replaces() {
    let (mut db, _, biz) = household();
    let home = db
        .add_account("Joint checking", "checking", None, None)
        .unwrap();
    db.apply_bank_changes(&[bank("b1", home, "2026-10-15", -6_400, false)], &[])
        .unwrap();
    let synced = line_id(&db, "Office Depot");
    db.set_txn_side(synced, Some(Side::Business)).unwrap();
    db.import_batch(&[row(
        home,
        "2026-10-15",
        -6_400,
        "OFFICE DEPOT #123",
        "Office supplies",
    )])
    .unwrap();
    assert_eq!(db.reconcile_bank(home).unwrap(), 1);
    let kept = line_id(&db, "OFFICE DEPOT #123");
    assert_eq!(db.txn_side(kept).unwrap(), Side::Business);
    assert_eq!(month(&db, Some(Side::Business)).1, 34_900 + 6_400);
    assert_sides_add_up(&db);
    let _ = biz;
}

#[test]
fn a_posted_bank_line_keeps_the_side_of_its_pending_line() {
    let (mut db, _, _) = household();
    let home = db
        .add_account("Joint checking", "checking", None, None)
        .unwrap();
    db.apply_bank_changes(&[bank("p1", home, "2026-10-15", -6_400, true)], &[])
        .unwrap();
    db.set_txn_side(line_id(&db, "Office Depot"), Some(Side::Business))
        .unwrap();
    let mut posted = bank("x1", home, "2026-10-16", -6_400, false);
    posted.replaces = Some("p1".into());
    db.apply_bank_changes(&[posted], &[]).unwrap();
    assert_eq!(
        db.txn_side(line_id(&db, "Office Depot")).unwrap(),
        Side::Business
    );
    assert_sides_add_up(&db);
}

#[test]
fn a_posted_or_statement_line_keeps_the_owner_of_the_line_it_replaces() {
    use fin_db::owners::Owner;
    let (mut db, _, _) = household();
    let home = db
        .add_account("Joint checking", "checking", None, None)
        .unwrap();
    let ana = Owner::Person("ana".into());
    db.apply_bank_changes(&[bank("p1", home, "2026-10-15", -6_400, true)], &[])
        .unwrap();
    db.set_txn_owner(line_id(&db, "Office Depot"), Some(&ana))
        .unwrap();
    let mut posted = bank("x1", home, "2026-10-16", -6_400, false);
    posted.replaces = Some("p1".into());
    db.apply_bank_changes(&[posted], &[]).unwrap();
    let id = line_id(&db, "Office Depot");
    assert_eq!(
        db.txn_owners().unwrap().get(&id),
        Some(&ana),
        "pending to posted"
    );
    db.import_batch(&[row(
        home,
        "2026-10-16",
        -6_400,
        "OFFICE DEPOT #123",
        "Office supplies",
    )])
    .unwrap();
    assert_eq!(db.reconcile_bank(home).unwrap(), 1);
    let kept = line_id(&db, "OFFICE DEPOT #123");
    assert_eq!(
        db.txn_owners().unwrap().get(&kept),
        Some(&ana),
        "bank to statement"
    );
}

#[test]
fn sides_parse_and_print() {
    assert_eq!(Side::parse(" Business ").unwrap(), Side::Business);
    assert_eq!(Side::parse("personal").unwrap().as_str(), "personal");
    assert!(Side::parse("both").is_err());
}
