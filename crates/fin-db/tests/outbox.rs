use chrono::NaiveDate;
use fin_core::Money;
use fin_db::documents::NewDoc;
use fin_db::ledger::NewTxn;
use fin_db::Db;
use serde_json::json;

fn line(a: fin_db::ledger::AccountId, cents: i64, payee: &str) -> NewTxn {
    NewTxn {
        account: a,
        day: NaiveDate::from_ymd_opt(2026, 11, 2).unwrap(),
        amount: Money::from_cents(cents),
        payee: payee.into(),
        memo: String::new(),
        category: Some("Fuel".into()),
        stream: None,
    }
}

#[test]
fn nothing_is_noted_while_sync_is_off() {
    let db = Db::open_in_memory().unwrap();
    let a = db.add_account("Joint", "checking", None, None).unwrap();
    db.add_txn(&line(a, -1250, "Shell")).unwrap();
    assert!(!db.sync_enabled().unwrap());
    assert!(db.sync_changes().unwrap().is_empty());
}

#[test]
fn new_rows_edits_and_deletes_are_noted_with_shareable_values() {
    let mut db = Db::open_in_memory().unwrap();
    db.set_sync_enabled(true).unwrap();
    let a = db.add_account("Joint", "checking", None, None).unwrap();
    let t = db.add_txn(&line(a, -1250, "Shell")).unwrap().unwrap();
    let changes = db.sync_changes().unwrap();
    assert_eq!(changes.len(), 2);
    let acct_gid = db.gid_of("account", a.0).unwrap().unwrap();
    assert_eq!(changes[0].table, "account");
    assert_eq!(changes[0].values["name"], json!("Joint"));
    let txn = &changes[1];
    assert_eq!(txn.gid, db.gid_of("txn", t).unwrap().unwrap());
    // The account is named by its gid and the category by its name, never local ids.
    assert_eq!(txn.values["account"], json!(acct_gid));
    assert_eq!(txn.values["category"], json!("Fuel"));
    assert_eq!(txn.values["cents"], json!(-1250));
    assert_eq!(txn.values["splits"], json!([]));
    let upto = changes.last().unwrap().seq;
    db.clear_sync_changes(upto).unwrap();
    assert!(db.sync_changes().unwrap().is_empty());

    // An edit notes just that field, twice edited is one change with the latest value.
    db.set_txn_note_tags(t, "first", "").unwrap();
    db.set_txn_note_tags(t, "second", "").unwrap();
    db.set_splits(t, &[("Fuel".into(), -1000), ("Snacks".into(), -250)])
        .unwrap();
    let c = db.sync_changes().unwrap();
    let fields: Vec<&String> = c.iter().flat_map(|c| c.values.keys()).collect();
    assert!(fields.contains(&&"note".to_string()));
    assert!(fields.contains(&&"splits".to_string()));
    let note = c.iter().find(|c| c.values.contains_key("note")).unwrap();
    assert_eq!(note.values["note"], json!("second"));
    let splits = c.iter().find(|c| c.values.contains_key("splits")).unwrap();
    assert_eq!(splits.values["splits"][1]["category"], json!("Snacks"));
    db.clear_sync_changes(c.iter().map(|c| c.seq).max().unwrap())
        .unwrap();

    // A deleted line is one delete, by gid, and earlier edits to it are dropped.
    let gid = db.gid_of("txn", t).unwrap().unwrap();
    db.set_txn_note_tags(t, "third", "").unwrap();
    db.connection()
        .execute("DELETE FROM txn WHERE id = ?1", [t])
        .unwrap();
    let c = db.sync_changes().unwrap();
    assert_eq!(c.len(), 1, "{c:?}");
    assert!(c[0].delete);
    assert_eq!(c[0].gid, gid);
    let _ = &mut db;
}

#[test]
fn changes_made_while_applying_a_partners_edits_are_not_noted() {
    let db = Db::open_in_memory().unwrap();
    db.set_sync_enabled(true).unwrap();
    db.set_sync_applying(true).unwrap();
    let a = db.add_account("Joint", "checking", None, None).unwrap();
    db.add_txn(&line(a, -1250, "Shell")).unwrap();
    assert!(db.sync_changes().unwrap().is_empty());
    db.set_sync_applying(false).unwrap();
}

#[test]
fn receipts_and_documents_are_noted_on_the_document() {
    let db = Db::open_in_memory().unwrap();
    let a = db.add_account("Joint", "checking", None, None).unwrap();
    let t = db.add_txn(&line(a, -1250, "Shell")).unwrap().unwrap();
    db.set_sync_enabled(true).unwrap();
    let d = db
        .add_document(&NewDoc {
            name: "r.pdf",
            kind: "Receipt",
            year: None,
            added: "2026-11-02",
            fields: "[]",
            body: "secret body",
            content: b"x",
        })
        .unwrap();
    db.link_receipt(d.id, t).unwrap();
    let c = db.sync_changes().unwrap();
    let doc = c.iter().find(|c| c.table == "document").unwrap();
    assert_eq!(doc.values["name"], json!("r.pdf"));
    assert_eq!(
        doc.values["txn"],
        json!(db.gid_of("txn", t).unwrap().unwrap())
    );
    // The file's text and bytes are not part of the metadata sent.
    assert!(!doc.values.contains_key("body") && !doc.values.contains_key("content"));
}
