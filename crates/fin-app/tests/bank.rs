use ed25519_dalek::SigningKey;
use fin_app::bank::{BankTransport, SecretStore};
use fin_app::App;
use fin_core::NaiveDate;
use fin_license::{issue, LicensePayload, APP_MAJOR};
use rand::rngs::OsRng;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[derive(Default)]
struct Secrets(RefCell<HashMap<String, String>>);
impl SecretStore for Secrets {
    fn get(&self, k: &str) -> Result<Option<String>, String> {
        Ok(self.0.borrow().get(k).cloned())
    }
    fn set(&self, k: &str, v: &str) -> Result<(), String> {
        self.0.borrow_mut().insert(k.into(), v.into());
        Ok(())
    }
    fn delete(&self, k: &str) -> Result<(), String> {
        self.0.borrow_mut().remove(k);
        Ok(())
    }
}

/// Canned service: answers each path with its latest canned answer and records what was sent.
#[derive(Default)]
struct Fake {
    answers: RefCell<HashMap<String, Vec<(u16, String)>>>,
    sent: RefCell<Vec<(String, Value)>>,
}
impl Fake {
    fn on(&self, path: &str, status: u16, body: Value) {
        // The newest answer for a path replaces any earlier one.
        self.answers
            .borrow_mut()
            .insert(path.into(), vec![(status, body.to_string())]);
    }
}
impl BankTransport for Fake {
    fn post(&self, path: &str, body: &Value) -> Result<(u16, String), String> {
        self.sent.borrow_mut().push((path.into(), body.clone()));
        let mut a = self.answers.borrow_mut();
        let q = a.get_mut(path).ok_or("no answer queued")?;
        Ok(if q.len() > 1 {
            q.remove(0)
        } else {
            q[0].clone()
        })
    }
}

fn app_with_plaid(plaid: bool) -> App {
    let sk = SigningKey::generate(&mut OsRng);
    let token = issue(
        &sk,
        &LicensePayload {
            product: "golden".into(),
            major: APP_MAJOR,
            issued: d(2026, 11, 1),
            plaid_until: plaid.then(|| d(2027, 11, 1)),
            buyer: "b".into(),
            core: None,
        },
    );
    let app = App::in_memory()
        .unwrap()
        .with_public_key(Some(sk.verifying_key()))
        .with_clock(|| d(2026, 11, 23));
    app.activate_license(&token, d(2026, 11, 23)).unwrap();
    app
}

fn page(added: Value, cursor: &str) -> Value {
    json!({
        "accounts": [{"account_id": "pa1", "name": "Total Checking", "mask": "4821",
                      "type": "depository", "subtype": "checking"}],
        "added": added, "modified": [], "removed": [],
        "next_cursor": cursor, "has_more": false
    })
}

fn tx(id: &str, date: &str, amount: f64, name: &str) -> Value {
    json!({"transaction_id": id, "account_id": "pa1", "date": date, "amount": amount,
           "name": name, "pending": false})
}

fn linked(app: &mut App, f: &Fake, s: &Secrets) {
    f.on(
        "/link/exchange",
        200,
        json!({"access_token": "access-1", "item_id": "item-1"}),
    );
    f.on(
        "/transactions/sync",
        200,
        page(
            json!([
                tx("t1", "2026-11-02", 12.5, "SHELL"),
                tx("t2", "2026-11-05", -2000.0, "PAYROLL")
            ]),
            "c1",
        ),
    );
    app.bank_finish_link(f, s, "public-1", "Chase").unwrap();
}

#[test]
fn linking_stores_the_token_in_secrets_and_syncs_the_first_batch() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    linked(&mut app, &f, &s);
    assert_eq!(s.get("plaid:item-1").unwrap().as_deref(), Some("access-1"));
    let items = app.bank_items().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].cursor, "c1");
    assert_eq!(items[0].institution, "Chase");
    let accts = app.accounts().unwrap();
    assert!(accts
        .iter()
        .any(|a| a.name == "Chase Total Checking ••4821"));
    assert_eq!(app.db().txn_count().unwrap(), 2);
    // The token never lands in the database.
    assert!(!app
        .db()
        .get_setting("bank.items")
        .unwrap()
        .unwrap()
        .contains("access-1"));
}

#[test]
fn a_second_sync_sends_the_saved_cursor_and_adds_only_what_is_new() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    linked(&mut app, &f, &s);
    f.on(
        "/transactions/sync",
        200,
        page(json!([tx("t3", "2026-11-09", 4.0, "COFFEE")]), "c2"),
    );
    let r = app.bank_sync(&f, &s, "item-1").unwrap();
    assert_eq!((r.added, r.updated), (1, 0));
    let last = f
        .sent
        .borrow()
        .iter()
        .rev()
        .find(|(p, _)| p == "/transactions/sync")
        .unwrap()
        .clone();
    assert_eq!(last.1["cursor"], "c1");
    assert_eq!(app.bank_items().unwrap()[0].cursor, "c2");
    assert_eq!(app.db().txn_count().unwrap(), 3);
}

#[test]
fn without_the_plaid_addon_nothing_is_sent() {
    let mut app = app_with_plaid(false);
    let (f, s) = (Fake::default(), Secrets::default());
    assert!(app
        .bank_link_token(&f)
        .unwrap_err()
        .contains("Plaid add-on"));
    assert!(app.bank_finish_link(&f, &s, "p", "Chase").is_err());
    assert!(f.sent.borrow().is_empty());
}

#[test]
fn link_token_request_carries_the_licence_and_a_stable_random_user() {
    let app = app_with_plaid(true);
    let f = Fake::default();
    f.on("/link/token", 200, json!({"link_token": "link-1"}));
    assert_eq!(app.bank_link_token(&f).unwrap(), "link-1");
    assert_eq!(app.bank_link_token(&f).unwrap(), "link-1");
    let sent = f.sent.borrow();
    assert!(sent[0].1["licence"].as_str().unwrap().contains('.'));
    assert_eq!(sent[0].1["client_user_id"], sent[1].1["client_user_id"]);
    assert_eq!(sent[0].1["client_user_id"].as_str().unwrap().len(), 24);
}

#[test]
fn synced_lines_that_a_statement_already_covers_are_dropped() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    // The statement for the account is already imported, with the Shell line a day later.
    app.import_statement(
        b"Date,Description,Amount\n11/03/2026,SHELL OIL 123,-12.50\n",
        "Chase Total Checking \u{2022}\u{2022}4821",
        "checking",
    )
    .unwrap();
    f.on(
        "/link/exchange",
        200,
        json!({"access_token": "a", "item_id": "item-1"}),
    );
    f.on(
        "/transactions/sync",
        200,
        page(
            json!([
                tx("t1", "2026-11-02", 12.5, "SHELL"),
                tx("t2", "2026-11-05", 7.0, "COFFEE")
            ]),
            "c1",
        ),
    );
    let r = app.bank_finish_link(&f, &s, "p", "Chase").unwrap();
    assert_eq!((r.added, r.reconciled), (2, 1));
    // The statement line and the unmatched coffee remain.
    assert_eq!(app.db().txn_count().unwrap(), 2);
}

#[test]
fn login_required_marks_the_bank_and_stops_further_syncs() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    linked(&mut app, &f, &s);
    f.on(
        "/transactions/sync",
        400,
        json!({"error_code": "ITEM_LOGIN_REQUIRED", "error_message": "x"}),
    );
    let e = app.bank_sync(&f, &s, "item-1").unwrap_err();
    assert!(e.contains("sign in again"));
    assert_eq!(app.bank_items().unwrap()[0].status, "login_required");
    let before = f.sent.borrow().len();
    assert!(app.bank_sync(&f, &s, "item-1").is_err());
    assert_eq!(f.sent.borrow().len(), before);
}

#[test]
fn a_failed_sync_does_not_move_the_cursor() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    linked(&mut app, &f, &s);
    f.on(
        "/transactions/sync",
        500,
        json!({"error_code": "INTERNAL", "error_message": "boom"}),
    );
    assert!(app.bank_sync(&f, &s, "item-1").is_err());
    assert_eq!(app.bank_items().unwrap()[0].cursor, "c1");
}

#[test]
fn paused_banks_do_not_sync_and_resume_works() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    linked(&mut app, &f, &s);
    app.bank_set_paused("item-1", true).unwrap();
    assert!(app
        .bank_sync(&f, &s, "item-1")
        .unwrap_err()
        .contains("paused"));
    f.on("/transactions/sync", 200, page(json!([]), "c9"));
    app.bank_set_paused("item-1", false).unwrap();
    app.bank_sync(&f, &s, "item-1").unwrap();
    assert_eq!(app.bank_items().unwrap()[0].cursor, "c9");
}

#[test]
fn unlinking_deletes_the_token_synced_lines_and_the_item_but_keeps_statements() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    linked(&mut app, &f, &s);
    app.import_statement(
        b"Date,Description,Amount\n10/01/2026,OLD,-1.00\n",
        "Savings",
        "savings",
    )
    .unwrap();
    f.on("/item/remove", 200, json!({}));
    assert_eq!(app.bank_unlink(&f, &s, "item-1").unwrap(), 2);
    assert!(s.get("plaid:item-1").unwrap().is_none());
    assert!(app.bank_items().unwrap().is_empty());
    assert_eq!(app.db().txn_count().unwrap(), 1);
    assert!(f.sent.borrow().iter().any(|(p, _)| p == "/item/remove"));
}

#[test]
fn unlinking_still_cleans_up_when_plaid_is_unreachable() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    linked(&mut app, &f, &s);
    // No /item/remove answer queued: the transport errors.
    app.bank_unlink(&f, &s, "item-1").unwrap();
    assert!(s.get("plaid:item-1").unwrap().is_none());
    assert!(app.bank_items().unwrap().is_empty());
}

#[test]
fn sync_all_reports_each_bank_separately() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    linked(&mut app, &f, &s);
    f.on("/transactions/sync", 200, page(json!([]), "c5"));
    let out = app.bank_sync_all(&f, &s).unwrap();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].bank, "Chase");
    assert!(out[0].report.is_some() && out[0].error.is_none());
}

#[test]
fn unknown_banks_are_refused() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    assert!(app.bank_sync(&f, &s, "nope").is_err());
    assert!(app.bank_unlink(&f, &s, "nope").is_err());
    assert!(app.bank_set_paused("nope", true).is_err());
}

#[test]
fn erasing_everything_does_not_orphan_a_linked_bank() {
    // Erasing would forget the bank while its access token stayed in the keychain and the
    // Plaid connection stayed live, so it asks for the banks to be unlinked first.
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    linked(&mut app, &f, &s);
    let err = app.erase_all_data("DELETE").unwrap_err();
    assert!(err.contains("nlink"), "{err}");
    assert_eq!(app.bank_items().unwrap().len(), 1, "nothing was erased");
    f.on("/item/remove", 200, json!({}));
    app.bank_unlink(&f, &s, "item-1").unwrap();
    app.erase_all_data("DELETE").unwrap();
    assert!(s.get("plaid:item-1").unwrap().is_none());
}

#[test]
fn a_line_for_an_account_plaid_did_not_describe_is_still_kept() {
    // The cursor moves past every line in a sync, so a line left out here would never come back.
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    linked(&mut app, &f, &s);
    let mut stray = tx("t9", "2026-11-10", 40.0, "HARDWARE STORE");
    stray["account_id"] = json!("pa-unknown-7788");
    f.on("/transactions/sync", 200, page(json!([stray]), "c2"));
    let r = app.bank_sync(&f, &s, "item-1").unwrap();
    assert_eq!((r.added, r.skipped), (1, 0));
    assert_eq!(app.db().txn_count().unwrap(), 3);
    let rows = app.transactions("2026-11-10", "2026-11-10", false).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].amount_cents, -4_000);
    assert!(rows[0].account.starts_with("Chase"), "{}", rows[0].account);
    // A later sync of the same account goes to the same place.
    let accounts_before = app.accounts().unwrap().len();
    let mut again = tx("t10", "2026-11-11", 5.0, "HARDWARE STORE");
    again["account_id"] = json!("pa-unknown-7788");
    f.on("/transactions/sync", 200, page(json!([again]), "c3"));
    app.bank_sync(&f, &s, "item-1").unwrap();
    let rows = app.transactions("2026-11-10", "2026-11-11", false).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].account, rows[1].account);
    assert_eq!(app.accounts().unwrap().len(), accounts_before);
}

/// The same history as `linked`, as Plaid sends it for a second connection to the same bank:
/// new item, new account and transaction ids.
fn relinked(app: &mut App, f: &Fake, s: &Secrets) {
    f.on(
        "/link/exchange",
        200,
        json!({"access_token": "access-2", "item_id": "item-2"}),
    );
    let mut a = tx("n1", "2026-11-02", 12.5, "SHELL");
    let mut b = tx("n2", "2026-11-05", -2000.0, "PAYROLL");
    a["account_id"] = json!("pb1");
    b["account_id"] = json!("pb1");
    let mut p = page(json!([a, b]), "d1");
    p["accounts"][0]["account_id"] = json!("pb1");
    f.on("/transactions/sync", 200, p);
    app.bank_finish_link(f, s, "public-2", "Chase").unwrap();
}

#[test]
fn connecting_the_same_bank_again_does_not_count_its_history_twice() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    linked(&mut app, &f, &s);
    relinked(&mut app, &f, &s);
    assert_eq!(app.db().txn_count().unwrap(), 2, "history counted once");
    let status = |app: &App, id: &str| {
        app.bank_items()
            .unwrap()
            .into_iter()
            .find(|i| i.item_id == id)
            .unwrap()
            .status
    };
    assert_eq!(
        status(&app, "item-1"),
        "paused",
        "the old connection is set aside"
    );
    assert_eq!(status(&app, "item-2"), "active");

    // Even if the old one is resumed, lines both report are counted once, whichever is first.
    app.bank_set_paused("item-1", false).unwrap();
    let mut p = page(json!([tx("t3", "2026-11-09", 4.0, "COFFEE")]), "c2");
    f.on("/transactions/sync", 200, p.clone());
    app.bank_sync(&f, &s, "item-1").unwrap();
    let mut n3 = tx("n3", "2026-11-09", 4.0, "COFFEE");
    n3["account_id"] = json!("pb1");
    p = page(json!([n3]), "d2");
    p["accounts"][0]["account_id"] = json!("pb1");
    f.on("/transactions/sync", 200, p);
    app.bank_sync(&f, &s, "item-2").unwrap();
    assert_eq!(app.db().txn_count().unwrap(), 3);

    // Unlinking the old connection keeps what the new one reports.
    f.on("/item/remove", 200, json!({}));
    app.bank_unlink(&f, &s, "item-1").unwrap();
    assert_eq!(app.db().txn_count().unwrap(), 3);
}

#[test]
fn genuine_repeats_from_one_connection_are_all_kept() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    linked(&mut app, &f, &s);
    // Two identical coffees in one sync, and a third identical one in the next.
    f.on(
        "/transactions/sync",
        200,
        page(
            json!([
                tx("t3", "2026-11-09", 4.0, "COFFEE"),
                tx("t4", "2026-11-09", 4.0, "COFFEE")
            ]),
            "c2",
        ),
    );
    app.bank_sync(&f, &s, "item-1").unwrap();
    f.on(
        "/transactions/sync",
        200,
        page(json!([tx("t5", "2026-11-09", 4.0, "COFFEE")]), "c3"),
    );
    app.bank_sync(&f, &s, "item-1").unwrap();
    assert_eq!(app.db().txn_count().unwrap(), 5);

    // A second connection that sends the three coffees and the earlier history matches them
    // one for one, and nothing is added or lost.
    f.on(
        "/link/exchange",
        200,
        json!({"access_token": "access-2", "item_id": "item-2"}),
    );
    let lines: Vec<Value> = [
        ("n1", "2026-11-02", 12.5, "SHELL"),
        ("n2", "2026-11-05", -2000.0, "PAYROLL"),
        ("n3", "2026-11-09", 4.0, "COFFEE"),
        ("n4", "2026-11-09", 4.0, "COFFEE"),
        ("n5", "2026-11-09", 4.0, "COFFEE"),
        ("n6", "2026-11-09", 4.0, "COFFEE"),
    ]
    .iter()
    .map(|(id, day, amt, name)| {
        let mut t = tx(id, day, *amt, name);
        t["account_id"] = json!("pb1");
        t
    })
    .collect();
    let mut p = page(json!(lines), "d1");
    p["accounts"][0]["account_id"] = json!("pb1");
    f.on("/transactions/sync", 200, p);
    app.bank_finish_link(&f, &s, "public-2", "Chase").unwrap();
    // The fourth coffee is new: it was only seen by the second connection.
    assert_eq!(app.db().txn_count().unwrap(), 6);
}

#[test]
fn bank_lines_then_the_statement_then_a_posted_pending_line_count_each_purchase_once() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    f.on(
        "/link/exchange",
        200,
        json!({"access_token": "a", "item_id": "item-1"}),
    );
    // The bank sends pay, a fuel purchase and a still-pending grocery run.
    let mut pend = tx("p1", "2026-11-06", 31.0, "GROCER");
    pend["pending"] = json!(true);
    f.on(
        "/transactions/sync",
        200,
        page(
            json!([
                tx("t1", "2026-11-01", -2000.0, "ACME PAYROLL"),
                tx("t2", "2026-11-02", 12.5, "SHELL"),
                pend
            ]),
            "c1",
        ),
    );
    app.bank_finish_link(&f, &s, "p", "Chase").unwrap();
    // The grocery run posts under a new id.
    let mut posted = tx("t3", "2026-11-07", 31.0, "GROCER");
    posted["pending_transaction_id"] = json!("p1");
    f.on("/transactions/sync", 200, page(json!([posted]), "c2"));
    app.bank_sync(&f, &s, "item-1").unwrap();
    // Then the month's statement arrives, worded its own way and a day off on the fuel.
    app.import_statement(
        b"Date,Description,Amount\n11/01/2026,ACME PAYROLL DIR DEP,2000.00\n11/03/2026,SHELL OIL 123,-12.50\n11/07/2026,GROCER #9,-31.00\n",
        "Chase Total Checking \u{2022}\u{2022}4821",
        "checking",
    )
    .unwrap();
    let rows = app
        .cash_flow(d(2026, 11, 1), d(2026, 11, 30), "month")
        .unwrap();
    let (inc, out): (i64, i64) = (
        rows.iter().map(|r| r.income_cents).sum(),
        rows.iter().map(|r| r.spending_cents).sum(),
    );
    assert_eq!((inc, out), (200_000, 1_250 + 3_100));
    assert_eq!(app.db().txn_count().unwrap(), 3);
}

#[test]
fn what_you_did_to_a_bank_line_moves_to_the_statement_line_that_replaces_it() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    f.on(
        "/link/exchange",
        200,
        json!({"access_token": "a", "item_id": "item-1"}),
    );
    f.on(
        "/transactions/sync",
        200,
        page(json!([tx("t1", "2026-11-04", 60.0, "QUILL BOOKS")]), "c1"),
    );
    app.bank_finish_link(&f, &s, "p", "Chase").unwrap();
    let id = app.transactions("2026-11-01", "2026-11-30", false).unwrap()[0].id;
    app.set_category(id, "Gifts", false).unwrap();
    app.set_note_tags(id, "Birthday present", "family").unwrap();
    let doc = app
        .vault_add(
            "books.txt",
            b"Quill Books\n12 Main St\n11/04/2026 4:32 PM\nNovel 60.00\nTOTAL $60.00\nVISA ****1234\nThank you",
        )
        .unwrap();
    app.link_receipt(doc.id, id).unwrap();
    app.import_statement(
        b"Date,Description,Amount\n11/05/2026,QUILL BOOKS LLC,-60.00\n",
        "Chase Total Checking \u{2022}\u{2022}4821",
        "checking",
    )
    .unwrap();
    let rows = app.transactions("2026-11-01", "2026-11-30", false).unwrap();
    assert_eq!(rows.len(), 1);
    let line = &rows[0];
    assert_eq!(line.payee, "QUILL BOOKS LLC");
    assert_eq!(line.category.as_deref(), Some("Gifts"));
    assert_eq!(line.note, "Birthday present");
    assert_eq!(line.tags, vec!["family".to_string()]);
    let r = app.match_receipts().unwrap();
    assert_eq!(r.items[0].linked.as_ref().map(|t| t.id), Some(line.id));
}

#[test]
fn each_bank_remembers_its_last_good_sync_and_last_error() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    linked(&mut app, &f, &s);
    let i = &app.bank_items().unwrap()[0];
    assert_eq!(i.last_synced, "2026-11-23");
    assert_eq!(i.last_error, "");
    f.on(
        "/transactions/sync",
        500,
        json!({"error_code": "INTERNAL", "error_message": "boom"}),
    );
    assert!(app.bank_sync(&f, &s, "item-1").is_err());
    let i = &app.bank_items().unwrap()[0];
    assert_eq!(
        i.last_synced, "2026-11-23",
        "a failure keeps the last good day"
    );
    assert!(!i.last_error.is_empty());
    f.on("/transactions/sync", 200, page(json!([]), "c2"));
    app.bank_sync(&f, &s, "item-1").unwrap();
    assert_eq!(app.bank_items().unwrap()[0].last_error, "");
}

#[test]
fn items_saved_before_health_fields_still_load() {
    let old = r#"[{"itemId":"x","institution":"Old Bank","cursor":"c","status":"active"}]"#;
    let v: Vec<fin_plaid::LinkedItem> = serde_json::from_str(old).unwrap();
    assert_eq!(
        (v[0].last_synced.as_str(), v[0].last_error.as_str()),
        ("", "")
    );
}

#[test]
fn signing_in_again_keeps_the_same_connection_and_history() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    linked(&mut app, &f, &s);
    f.on(
        "/transactions/sync",
        400,
        json!({"error_code": "ITEM_LOGIN_REQUIRED", "error_message": "x"}),
    );
    assert!(app.bank_sync(&f, &s, "item-1").is_err());
    f.on("/link/token", 200, json!({"link_token": "link-update"}));
    assert_eq!(
        app.bank_relink_token(&f, &s, "item-1").unwrap(),
        "link-update"
    );
    let (_, body) = f.sent.borrow().last().cloned().unwrap();
    assert_eq!(body["access_token"], "access-1");
    // Back from Plaid: the same item syncs again; nothing is exchanged.
    f.on(
        "/transactions/sync",
        200,
        page(json!([tx("t3", "2026-11-20", 9.0, "CAFE")]), "c2"),
    );
    let before = f.sent.borrow().len();
    let r = app.bank_finish_link(&f, &s, "public-2", "Chase").unwrap();
    assert_eq!(r.added, 1);
    assert!(f.sent.borrow()[before..]
        .iter()
        .all(|(p, _)| p != "/link/exchange"));
    let items = app.bank_items().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(
        (items[0].status.as_str(), items[0].cursor.as_str()),
        ("active", "c2")
    );
}

#[test]
fn an_older_service_falls_back_to_linking_as_new() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    linked(&mut app, &f, &s);
    f.on("/link/token", 200, json!({"link_token": "link-new"}));
    app.bank_relink_token(&f, &s, "item-1").unwrap();
    // The old sign-in still fails, so the returned token is exchanged as a new connection.
    f.on(
        "/transactions/sync",
        400,
        json!({"error_code": "ITEM_LOGIN_REQUIRED", "error_message": "x"}),
    );
    f.on(
        "/link/exchange",
        200,
        json!({"access_token": "access-2", "item_id": "item-2"}),
    );
    let _ = app.bank_finish_link(&f, &s, "public-2", "Chase");
    assert!(f.sent.borrow().iter().any(|(p, _)| p == "/link/exchange"));
    assert!(app
        .bank_items()
        .unwrap()
        .iter()
        .any(|i| i.item_id == "item-2"));
    assert!(app.bank_relink_token(&f, &s, "nope").is_err());
}

#[test]
fn the_bank_logo_is_asked_for_once_and_kept() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    f.on(
        "/institution",
        200,
        json!({"name": "Chase", "logo": "iVBORw0KGgo=", "primary_color": "#095AA6"}),
    );
    linked(&mut app, &f, &s);
    let item = &app.bank_items().unwrap()[0];
    assert_eq!(item.logo, "data:image/png;base64,iVBORw0KGgo=");
    assert_eq!(item.color, "#095aa6");
    assert!(item.logo_checked);
    let (path, body) = f
        .sent
        .borrow()
        .iter()
        .find(|(p, _)| p == "/institution")
        .cloned()
        .unwrap();
    assert_eq!(path, "/institution");
    assert_eq!(body["access_token"], "access-1");
    // A second sync doesn't ask again.
    app.bank_sync(&f, &s, "item-1").unwrap();
    let asked = f
        .sent
        .borrow()
        .iter()
        .filter(|(p, _)| p == "/institution")
        .count();
    assert_eq!(asked, 1);
}

#[test]
fn a_missing_or_odd_logo_leaves_the_initial() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    f.on(
        "/institution",
        200,
        json!({"name": "Tiny CU", "logo": "<svg onload=x>", "primary_color": "red"}),
    );
    linked(&mut app, &f, &s);
    let item = &app.bank_items().unwrap()[0];
    assert_eq!(item.logo, "");
    assert_eq!(item.color, "");
    assert!(item.logo_checked);
}

#[test]
fn a_service_without_the_logo_path_still_links() {
    let mut app = app_with_plaid(true);
    let (f, s) = (Fake::default(), Secrets::default());
    linked(&mut app, &f, &s);
    let item = &app.bank_items().unwrap()[0];
    assert_eq!(item.logo, "");
    assert!(
        !item.logo_checked,
        "asks again next sync once the service answers"
    );
}
