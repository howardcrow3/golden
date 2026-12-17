//! Assistants suggest changes; only the person's Approve in Golden makes them.
use chrono::NaiveDate;
use fin_app::mcp::handle;
use fin_app::proposals::{ProposedChange, Status};
use fin_app::App;
use serde_json::{json, Value};

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn app() -> App {
    let mut app = App::in_memory().unwrap().with_clock(|| d(2026, 11, 20));
    app.license_status(d(2026, 11, 20)).unwrap();
    app.import_statement(
        "Date,Description,Amount\n11/01/2026,ACME PAYROLL,5000.00\n11/05/2026,CORNER BISTRO,-42.00\n11/12/2026,CORNER BISTRO,-38.00\n"
            .as_bytes(),
        "Checking",
        "checking",
    )
    .unwrap();
    app.set_assistant_access(true).unwrap();
    app.set_suggestions_allowed(true).unwrap();
    app
}

fn call(app: &App, name: &str, args: Value) -> (bool, String) {
    let line = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}});
    let r: Value = serde_json::from_str(&handle(app, &line.to_string()).unwrap()).unwrap();
    (
        r["result"]["isError"] == true,
        r["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .to_string(),
    )
}

fn bistro_ids(app: &App) -> Vec<i64> {
    app.transactions("2026-11-01", "2026-11-30", false)
        .unwrap()
        .into_iter()
        .filter(|t| t.payee.contains("BISTRO"))
        .map(|t| t.id)
        .collect()
}

#[test]
fn a_suggested_category_waits_and_changes_nothing_until_approved() {
    let mut a = app();
    let id = bistro_ids(&a)[0];
    let before = a.transactions("2026-11-01", "2026-11-30", false).unwrap();
    let (failed, text) = call(
        &a,
        "propose_category",
        json!({"txnId": id, "category": "Dining", "remember": true, "reason": "It's a restaurant."}),
    );
    assert!(!failed, "{text}");
    let reply: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(reply["status"], "waiting for the person");
    assert!(reply["summary"].as_str().unwrap().contains("CORNER BISTRO"));
    assert!(reply["summary"].as_str().unwrap().contains("Dining"));
    assert_eq!(
        a.transactions("2026-11-01", "2026-11-30", false).unwrap(),
        before
    );

    let pending = a.pending_proposals().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].reason, "It's a restaurant.");
    let done = a.approve_proposal(&pending[0].id).unwrap();
    assert_eq!(done.status, Status::Approved);
    assert!(
        done.result.unwrap().contains("1 more"),
        "remember filed the other visit too"
    );
    for t in a.transactions("2026-11-01", "2026-11-30", false).unwrap() {
        if t.payee.contains("BISTRO") {
            assert_eq!(t.category.as_deref(), Some("Dining"));
        }
    }
    assert!(a.pending_proposals().unwrap().is_empty());
    // It can't be approved or declined twice.
    assert!(a.approve_proposal(&done.id).is_err());
    assert!(a.decline_proposal(&done.id).is_err());
    let (_, text) = call(&a, "suggestions", json!({}));
    assert!(text.contains("approved"));
}

#[test]
fn declined_suggestions_change_nothing() {
    let a = app();
    let (_, text) = call(
        &a,
        "propose_budget",
        json!({"category":"Dining","monthlyCents":30000,"reason":"x"}),
    );
    let id = serde_json::from_str::<Value>(&text).unwrap()["suggestionId"]
        .as_str()
        .unwrap()
        .to_string();
    let p = a.decline_proposal(&id).unwrap();
    assert_eq!(p.status, Status::Declined);
    assert!(a.budgets().unwrap() == App::in_memory().unwrap().budgets().unwrap());
}

#[test]
fn suggestions_are_off_unless_turned_on_and_need_read_access_too() {
    let a = app();
    a.set_suggestions_allowed(false).unwrap();
    let (failed, text) = call(
        &a,
        "propose_budget",
        json!({"category":"Dining","monthlyCents":30000,"reason":"x"}),
    );
    assert!(
        failed && text.contains("Let assistants suggest changes"),
        "{text}"
    );
    a.set_suggestions_allowed(true).unwrap();
    a.set_assistant_access(false).unwrap();
    let (failed, text) = call(
        &a,
        "propose_budget",
        json!({"category":"Dining","monthlyCents":30000,"reason":"x"}),
    );
    assert!(failed && text.contains("Settings, Assistants"), "{text}");
    assert!(a.proposals().unwrap().is_empty());
}

#[test]
fn bad_suggestions_are_refused_with_reasons() {
    let a = app();
    for (tool, args, want) in [
        (
            "propose_category",
            json!({"txnId": 99999, "category": "Dining", "reason": ""}),
            "no transaction",
        ),
        (
            "propose_category",
            json!({"txnId": bistro_ids(&a)[0], "category": "  ", "reason": ""}),
            "category",
        ),
        (
            "propose_category",
            json!({"category": "Dining", "reason": ""}),
            "txnId",
        ),
        (
            "propose_goal",
            json!({"name":"Trip","targetCents":0,"byDate":"2027-06-01","reason":""}),
            "target",
        ),
        (
            "propose_goal",
            json!({"name":"Trip","targetCents":100,"byDate":"June","reason":""}),
            "",
        ),
        (
            "propose_budget",
            json!({"category":"Dining","monthlyCents":-5,"reason":""}),
            "monthly",
        ),
        (
            "propose_scenario",
            json!({"name":"Purple","question":"paint the house purple","reason":""}),
            "couldn't turn",
        ),
    ] {
        let (failed, text) = call(&a, tool, args);
        assert!(failed, "{tool} should be refused");
        assert!(text.contains(want), "{tool}: {text}");
    }
    assert!(a.proposals().unwrap().is_empty());
}

#[test]
fn goals_budgets_notes_and_scenarios_are_made_on_approval() {
    let mut a = app();
    let id = bistro_ids(&a)[0];
    for (tool, args) in [
        (
            "propose_goal",
            json!({"name":"Emergency fund","targetCents":1_000_000,"savedCents":200_000,"byDate":"2027-12-31","reason":"r"}),
        ),
        (
            "propose_budget",
            json!({"category":"total","monthlyCents":400_000,"reason":"r"}),
        ),
        (
            "propose_note",
            json!({"txnId": id, "note":"Lunch with Sam","tags":"work, lunch","reason":"r"}),
        ),
        (
            "propose_scenario",
            json!({"name":"Retire at 62","question":"what if I retire at 62","reason":"r"}),
        ),
    ] {
        let (failed, text) = call(&a, tool, args);
        assert!(!failed, "{tool}: {text}");
    }
    let mut pending = a.pending_proposals().unwrap();
    assert_eq!(pending.len(), 4);
    pending.reverse(); // oldest first
    for p in &pending {
        a.approve_proposal(&p.id)
            .unwrap_or_else(|e| panic!("{}: {e}", p.summary));
    }
    assert_eq!(a.goals().unwrap()[0].name, "Emergency fund");
    let budgets = serde_json::to_string(&a.budgets().unwrap()).unwrap();
    assert!(budgets.contains("400000"), "{budgets}");
    let t = a
        .transactions("2026-11-01", "2026-11-30", false)
        .unwrap()
        .into_iter()
        .find(|t| t.id == id)
        .unwrap();
    assert_eq!(t.note, "Lunch with Sam");
    assert_eq!(t.tags, vec!["work", "lunch"]);
    assert_eq!(a.list_scenarios().unwrap()[0].name, "Retire at 62");
}

#[test]
fn a_change_that_no_longer_works_is_marked_failed() {
    let mut a = app();
    let p = a
        .propose(
            ProposedChange::Category {
                txn_id: bistro_ids(&a)[0],
                category: "Dining".into(),
                remember: false,
            },
            "r",
        )
        .unwrap();
    a.erase_all_data("DELETE").unwrap();
    // Erasing removed the suggestion too.
    assert!(a.approve_proposal(&p.id).is_err());
    let a = app();
    a.set_assistant_access(true).unwrap();
    let p = a
        .propose(
            ProposedChange::Goal {
                goal: fin_app::goals::Goal {
                    id: String::new(),
                    name: "G".into(),
                    target_cents: 5,
                    saved_cents: 0,
                    by_date: "2027-01-01".into(),
                    ..Default::default()
                },
            },
            "r",
        )
        .unwrap();
    // The trial ends before the person approves: approving fails and says why.
    let mut a = a.with_clock(|| d(2027, 3, 1));
    let e = a.approve_proposal(&p.id).unwrap_err();
    assert!(e.contains("trial"), "{e}");
    let after = a.proposals().unwrap();
    assert_eq!(after[0].status, Status::Failed);
    assert!(after[0].result.as_deref().unwrap().contains("trial"));
    // And no new suggestions while the app is locked.
    let (failed, text) = call(
        &a,
        "propose_budget",
        json!({"category":"Dining","monthlyCents":1,"reason":""}),
    );
    assert!(failed && text.contains("trial"), "{text}");
}

#[test]
fn too_many_waiting_suggestions_are_refused() {
    let a = app();
    for i in 0..fin_app::proposals::MAX_PENDING {
        let (failed, text) = call(
            &a,
            "propose_budget",
            json!({"category":format!("C{i}"),"monthlyCents":100,"reason":""}),
        );
        assert!(!failed, "{text}");
    }
    let (failed, text) = call(
        &a,
        "propose_budget",
        json!({"category":"One more","monthlyCents":100,"reason":""}),
    );
    assert!(failed && text.contains("already waiting"), "{text}");
}

#[test]
fn propose_tools_are_marked_as_not_read_only_and_the_rest_are() {
    let a = app();
    let r: Value = serde_json::from_str(
        &handle(&a, r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#).unwrap(),
    )
    .unwrap();
    for t in r["result"]["tools"].as_array().unwrap() {
        let name = t["name"].as_str().unwrap();
        let ro = t["annotations"]["readOnlyHint"].as_bool().unwrap();
        assert_eq!(ro, !name.starts_with("propose_"), "{name}");
        assert_eq!(t["annotations"]["destructiveHint"], false, "{name}");
    }
}

#[test]
fn the_settings_page_shows_suggestions_and_the_choice() {
    let a = app();
    let (_, _) = call(
        &a,
        "propose_budget",
        json!({"category":"Dining","monthlyCents":100,"reason":""}),
    );
    let page = a.assistant_access().unwrap();
    assert!(page.suggest);
    assert_eq!(page.proposals.len(), 1);
    assert_eq!(page.proposals[0].status, Status::Pending);
    a.set_suggestions_allowed(false).unwrap();
    assert!(!a.assistant_access().unwrap().suggest);
}

#[test]
fn a_payment_goes_on_the_cancel_list_only_when_approved() {
    let mut a = app();
    let (failed, text) = call(
        &a,
        "propose_cancel_mark",
        json!({"payee":"STREAMFLIX","reason":"Unused for 3 months"}),
    );
    assert!(!failed, "{text}");
    assert!(text.contains("STREAMFLIX"));
    assert!(a.cancel_marks().unwrap().is_empty());
    let (_, list) = call(&a, "cancel_list", json!({}));
    assert_eq!(list, "[]");
    let id = a.pending_proposals().unwrap()[0].id.clone();
    a.approve_proposal(&id).unwrap();
    assert_eq!(a.cancel_marks().unwrap(), vec!["STREAMFLIX"]);
    let (_, _) = call(
        &a,
        "propose_cancel_mark",
        json!({"payee":"STREAMFLIX","on":false,"reason":"kept"}),
    );
    let id = a.pending_proposals().unwrap()[0].id.clone();
    assert!(a.pending_proposals().unwrap()[0].summary.contains("off"));
    a.approve_proposal(&id).unwrap();
    assert!(a.cancel_marks().unwrap().is_empty());
    assert!(call(&a, "propose_cancel_mark", json!({"payee":"  ","reason":""})).0);
}
