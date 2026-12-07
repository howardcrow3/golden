//! The app window and `golden --mcp` are two programs with the same database file open. This
//! drives both at once through real files: access switched in the window reaches the server
//! straight away, a suggestion made over the protocol shows up in the window, and the window's
//! approval is what the assistant then reads back.
use fin_app::App;
use fin_db::Db;
use serde_json::{json, Value};

fn rpc(server: &App, id: i64, name: &str, args: Value) -> Value {
    let line = json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":args}});
    let mut out = Vec::new();
    fin_app::mcp::serve(server, format!("{line}\n").as_bytes(), &mut out).unwrap();
    serde_json::from_slice(&out).unwrap()
}

fn text(r: &Value) -> &str {
    r["result"]["content"][0]["text"].as_str().unwrap()
}

#[test]
fn window_and_server_share_one_database() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("golden.db");
    let mut window = App::new(Db::open(&path).unwrap());
    window
        .import_statement(
            "Date,Description,Amount\n11/05/2026,CORNER BISTRO,-42.00\n".as_bytes(),
            "Checking",
            "checking",
        )
        .unwrap();
    let server = App::new(Db::open(&path).unwrap());

    // Off until the window turns it on; the server sees the change without restarting.
    assert!(text(&rpc(&server, 1, "accounts", json!({}))).contains("Settings, Assistants"));
    window.set_assistant_access(true).unwrap();
    let r = rpc(
        &server,
        2,
        "transactions",
        json!({"from":"2026-11-01","to":"2026-11-30"}),
    );
    let rows: Value = serde_json::from_str(text(&r)).unwrap();
    let id = rows["transactions"][0]["id"].as_i64().unwrap();

    // The server's call log is visible in the window.
    assert_eq!(window.assistant_access().unwrap().log.len(), 1);

    window.set_suggestions_allowed(true).unwrap();
    let r = rpc(
        &server,
        3,
        "propose_category",
        json!({"txnId": id, "category": "Dining", "reason": "restaurant"}),
    );
    assert_eq!(r["result"]["isError"], false, "{}", text(&r));
    let waiting = window.pending_proposals().unwrap();
    assert_eq!(waiting.len(), 1);
    window.approve_proposal(&waiting[0].id).unwrap();

    let r = rpc(&server, 4, "suggestions", json!({}));
    assert!(text(&r).contains("\"approved\""));
    let r = rpc(
        &server,
        5,
        "transactions",
        json!({"from":"2026-11-01","to":"2026-11-30","category":"dining"}),
    );
    let rows: Value = serde_json::from_str(text(&r)).unwrap();
    assert_eq!(rows["matched"], 1);

    // Turning access off in the window stops the server at once.
    window.set_assistant_access(false).unwrap();
    assert_eq!(
        rpc(&server, 6, "accounts", json!({}))["result"]["isError"],
        true
    );
}
