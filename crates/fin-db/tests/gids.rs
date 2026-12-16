use chrono::NaiveDate;
use fin_core::Money;
use fin_db::bank::BankTxn;
use fin_db::documents::NewDoc;
use fin_db::gids::SYNCED_TABLES;
use fin_db::ledger::NewTxn;
use fin_db::Db;

fn line(a: fin_db::ledger::AccountId, day: &str, cents: i64, payee: &str) -> NewTxn {
    NewTxn {
        account: a,
        day: day.parse::<NaiveDate>().unwrap(),
        amount: Money::from_cents(cents),
        payee: payee.into(),
        memo: String::new(),
        category: None,
        stream: None,
    }
}

#[test]
fn every_new_row_gets_a_household_id() {
    let mut db = Db::open_in_memory().unwrap();
    let a = db.add_account("Checking", "checking", None, None).unwrap();
    let t = db
        .add_txn(&line(a, "2026-11-02", -1250, "Shell"))
        .unwrap()
        .unwrap();
    db.set_splits(t, &[("Fuel".into(), -1000), ("Snacks".into(), -250)])
        .unwrap();
    db.add_document(&NewDoc {
        name: "r.pdf",
        kind: "Receipt",
        year: None,
        added: "2026-11-02",
        fields: "[]",
        body: "",
        content: b"x",
    })
    .unwrap();
    db.apply_bank_changes(
        &[BankTxn {
            external_id: "plaid-1".into(),
            account: a,
            day: "2026-11-03".parse().unwrap(),
            amount: Money::from_cents(-500),
            payee: "Cafe".into(),
            memo: String::new(),
            pending: false,
            replaces: None,
            category: None,
            item: String::new(),
        }],
        &[],
    )
    .unwrap();
    for t in SYNCED_TABLES {
        assert_eq!(db.rows_without_gid(t).unwrap(), 0, "{t}");
    }
    let acct = db.gid_of("account", a.0).unwrap().unwrap();
    assert!(acct.starts_with("a:") && acct.len() == 34, "{acct}");
    // A statement line's id is its account's id plus the import key, not the local row number.
    let g = db.gid_of("txn", t).unwrap().unwrap();
    assert_eq!(g, format!("d:{acct}|2026-11-02|-1250|Shell|#0"));
    assert_eq!(db.id_of_gid("txn", &g).unwrap(), Some(t));
    // A bank line's id is the bank's own id.
    assert!(db.id_of_gid("txn", "x:plaid-1").unwrap().is_some());
    assert!(db.gid_of("nope", 1).is_err());
}

#[test]
fn the_same_statement_in_the_same_account_gives_the_same_ids() {
    // Two computers sharing an account gid import the same file: identical txn gids, so sync
    // can collapse them into one line.
    let gids = |acct_gid: &str| {
        let db = Db::open_in_memory().unwrap();
        let a = db.add_account("Joint", "checking", None, None).unwrap();
        db.connection()
            .execute(
                "UPDATE account SET gid = ?1 WHERE id = ?2",
                rusqlite::params![acct_gid, a.0],
            )
            .unwrap();
        let x = db
            .add_txn(&line(a, "2026-11-02", -1250, "Shell"))
            .unwrap()
            .unwrap();
        let y = db.add_txn(&line(a, "2026-11-02", -1250, "Shell")).unwrap();
        (
            db.gid_of("txn", x).unwrap().unwrap(),
            y.map(|y| db.gid_of("txn", y).unwrap().unwrap()),
        )
    };
    let one = gids("a:joint");
    let two = gids("a:joint");
    assert_eq!(one, two);
}

#[test]
fn gids_never_change_after_edits_and_survive_delete_and_restore() {
    let db = Db::open_in_memory().unwrap();
    let a = db.add_account("Checking", "checking", None, None).unwrap();
    let t = db
        .add_txn(&line(a, "2026-11-02", -1250, "Shell"))
        .unwrap()
        .unwrap();
    let before = db.gid_of("txn", t).unwrap();
    db.delete_txns(&[t], "2026-11-05").unwrap();
    db.restore_txn(t).unwrap();
    assert_eq!(db.gid_of("txn", t).unwrap(), before);
}
