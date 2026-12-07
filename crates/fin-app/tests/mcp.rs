use fin_app::mcp::handle;
use fin_app::App;
use serde_json::{json, Value};

fn app() -> App {
    let mut app = App::in_memory().unwrap();
    app.import_statement(
        "Date,Description,Amount\n11/01/2026,ACME PAYROLL,5000.00\n11/03/2026,RENT PAYMENT LANDLORD,-1500.00\n"
            .as_bytes(),
        "Checking",
        "checking",
    )
    .unwrap();
    app.set_assistant_access(true).unwrap();
    app
}

fn ask(app: &App, v: Value) -> Value {
    serde_json::from_str(&handle(app, &v.to_string()).expect("a reply")).unwrap()
}

fn call(app: &App, name: &str, args: Value) -> Value {
    ask(
        app,
        json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}}),
    )
}

fn payload(r: &Value) -> Value {
    serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
}

#[test]
fn initialize_announces_tools() {
    let r = ask(
        &app(),
        json!({"jsonrpc":"2.0","id":7,"method":"initialize","params":{}}),
    );
    assert_eq!(r["id"], 7);
    assert_eq!(r["result"]["serverInfo"]["name"], "golden");
    assert!(r["result"]["capabilities"]["tools"].is_object());
}

#[test]
fn notifications_get_no_reply() {
    let a = app();
    assert!(handle(
        &a,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#
    )
    .is_none());
}

#[test]
fn the_tool_list_is_read_only() {
    let r = ask(
        &app(),
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
    );
    let names: Vec<&str> = r["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"balance_sheet") && names.contains(&"cash_flow"));
    for forbidden in [
        "import", "delete", "set_", "save", "restore", "activate", "apply",
    ] {
        assert!(
            names.iter().all(|n| !n.contains(forbidden)),
            "{forbidden} must not be exposed"
        );
    }
    assert!(r["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .all(|t| t["inputSchema"]["type"] == "object"));
}

#[test]
fn tools_return_real_numbers() {
    let a = app();
    let accts = payload(&call(&a, "accounts", json!({})));
    assert_eq!(accts[0]["balanceCents"], 350_000);
    let sheet = payload(&call(&a, "balance_sheet", json!({})));
    assert_eq!(sheet["netWorthCents"], 350_000);
    let flow = payload(&call(
        &a,
        "cash_flow",
        json!({"from":"2026-11-01","to":"2026-11-30","grain":"month"}),
    ));
    assert_eq!(flow[0]["incomeCents"], 500_000);
    assert_eq!(flow[0]["spendingCents"], 150_000);
    let alloc = payload(&call(
        &a,
        "suggest_allocation",
        json!({"yearlySavingsCents": 100_000}),
    ));
    assert_eq!(alloc["yearlySavingsCents"], 100_000);
}

#[test]
fn tool_failures_are_readable_results_not_protocol_errors() {
    let a = app();
    let r = call(
        &a,
        "cash_flow",
        json!({"from":"nope","to":"2026-11-30","grain":"month"}),
    );
    assert_eq!(r["result"]["isError"], true);
    assert!(r.get("error").is_none());
    let r = call(&a, "cash_flow", json!({"grain":"month"}));
    assert!(r["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("Missing"));
    let r = call(&a, "forecast", json!({"months": 99}));
    assert_eq!(r["result"]["isError"], true);
    let r = call(&a, "wipe_everything", json!({}));
    assert!(r["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("Unknown tool"));
}

#[test]
fn bad_requests_get_protocol_errors() {
    let a = app();
    let r: Value = serde_json::from_str(&handle(&a, "{nope").unwrap()).unwrap();
    assert_eq!(r["error"]["code"], -32700);
    let r = ask(
        &a,
        json!({"jsonrpc":"2.0","id":2,"method":"does/not/exist"}),
    );
    assert_eq!(r["error"]["code"], -32601);
    let r = ask(&a, json!({"jsonrpc":"2.0","id":3}));
    assert_eq!(r["error"]["code"], -32600);
}

#[test]
fn calling_tools_never_changes_the_data() {
    let a = app();
    let before = a.accounts().unwrap();
    for t in ["accounts", "balance_sheet"] {
        call(&a, t, json!({}));
    }
    assert_eq!(a.accounts().unwrap(), before);
}

#[test]
fn serve_answers_each_line_and_skips_notifications() {
    let a = app();
    let input = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n\n{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n";
    let mut out = Vec::new();
    fin_app::mcp::serve(&a, input.as_bytes(), &mut out).unwrap();
    let lines: Vec<&str> = std::str::from_utf8(&out).unwrap().lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("\"id\":1"));
    assert!(lines[1].contains("balance_sheet"));
}

#[test]
fn data_dir_follows_each_os() {
    use fin_app::mcp::data_dir;
    use std::path::PathBuf;
    let env = |k: &str| match k {
        "HOME" => Some("/Users/h".to_string()),
        "APPDATA" => Some("C:\\Users\\h\\AppData\\Roaming".to_string()),
        _ => None,
    };
    assert_eq!(
        data_dir("macos", "com.highturtle.golden", env),
        Some(PathBuf::from(
            "/Users/h/Library/Application Support/com.highturtle.golden"
        ))
    );
    assert_eq!(
        data_dir("windows", "com.highturtle.golden", env),
        Some(PathBuf::from("C:\\Users\\h\\AppData\\Roaming").join("com.highturtle.golden"))
    );
    assert_eq!(
        data_dir("linux", "x", env),
        Some(PathBuf::from("/Users/h/.local/share/x"))
    );
    assert_eq!(data_dir("macos", "x", |_| None), None);
}

#[test]
fn recurring_is_offered_and_works() {
    let a = app();
    let r = call(
        &a,
        "recurring",
        json!({"from":"2026-01-01","to":"2026-12-31"}),
    );
    assert_eq!(r["result"]["isError"], false);
    assert!(payload(&r).is_array());
}

#[test]
fn debt_plan_is_offered_and_works() {
    let a = app();
    let r = call(&a, "debt_plan", json!({"extraCents": 0}));
    assert_eq!(r["result"]["isError"], false);
    assert!(payload(&r)["debts"].is_array());
}

#[test]
fn insights_are_offered_and_work() {
    let a = app();
    let r = call(&a, "insights", json!({}));
    assert_eq!(r["result"]["isError"], false);
    assert!(payload(&r).is_array());
}

#[test]
fn net_worth_history_is_offered_and_checks_its_input() {
    let a = app();
    let r = call(&a, "net_worth_history", json!({"months": 3}));
    assert_eq!(payload(&r).as_array().unwrap().len(), 3);
    assert_eq!(
        call(&a, "net_worth_history", json!({"months": 0}))["result"]["isError"],
        true
    );
}

#[test]
fn planning_tools_answer_from_the_saved_household_and_change_nothing() {
    let a = app();
    let before = a.household().unwrap();
    let plan = payload(&call(&a, "retirement_plan", json!({})));
    assert!(plan["successRate"].as_f64().unwrap() >= 0.0);
    assert!(plan["legacy"]["grossCents"].is_i64());
    assert!(plan["alerts"].is_array());
    let spend = payload(&call(&a, "safe_spend", json!({"target": 0.85})));
    assert!(spend["spendingCents"].is_i64());
    let when = payload(&call(&a, "retire_when", json!({"target": 0.8})));
    assert!(!when["tries"].as_array().unwrap().is_empty());
    assert_eq!(a.household().unwrap(), before);
}

#[test]
fn planning_tool_errors_are_readable_results() {
    let a = app();
    let r = call(&a, "safe_spend", json!({}));
    assert_eq!(r["result"]["isError"], true);
    assert!(r["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("target"));
    let r = call(&a, "investment_checkup", json!({"risk": "reckless"}));
    assert_eq!(r["result"]["isError"], true);
    let r = call(&a, "investment_checkup", json!({"risk": "moderate"}));
    assert!(r["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("at least one"));
}

#[test]
fn access_is_off_until_turned_on_and_calls_say_how() {
    let a = App::in_memory().unwrap();
    assert!(!a.assistant_access().unwrap().enabled);
    let r = call(&a, "accounts", json!({}));
    assert_eq!(r["result"]["isError"], true);
    let msg = r["result"]["content"][0]["text"].as_str().unwrap();
    assert!(msg.contains("Settings, Assistants"), "{msg}");
    // Refused calls are not logged as reads.
    assert!(a.assistant_access().unwrap().log.is_empty());
    // The assistant can still connect and see what it could use.
    let r = ask(&a, json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}));
    assert!(!r["result"]["tools"].as_array().unwrap().is_empty());
    a.set_assistant_access(true).unwrap();
    assert_eq!(call(&a, "accounts", json!({}))["result"]["isError"], false);
    a.set_assistant_access(false).unwrap();
    assert_eq!(call(&a, "accounts", json!({}))["result"]["isError"], true);
}

#[test]
fn each_call_is_logged_newest_first_without_its_answer() {
    let a = app();
    call(&a, "accounts", json!({}));
    call(&a, "cash_flow", json!({"grain":"month"}));
    let log = a.assistant_access().unwrap().log;
    assert_eq!(log.len(), 2);
    assert_eq!(log[0].tool, "cash_flow");
    assert!(!log[0].ok);
    assert_eq!(log[1].tool, "accounts");
    assert!(log[1].ok && log[1].at > 1_700_000_000);
    let raw = serde_json::to_string(&log).unwrap();
    assert!(!raw.contains("350000") && !raw.contains("Checking"));
    for _ in 0..(fin_app::mcp::LOG_KEEP + 5) {
        call(&a, "balance_sheet", json!({}));
    }
    assert_eq!(
        a.assistant_access().unwrap().log.len(),
        fin_app::mcp::LOG_KEEP
    );
    assert!(a.clear_assistant_log().unwrap().log.is_empty());
}

#[test]
fn turning_access_on_is_a_connection_that_ends_private_mode() {
    let a = App::in_memory().unwrap();
    let c = a.connections().unwrap();
    let item = c.items.iter().find(|i| i.name.contains("MCP")).unwrap();
    assert!(!item.in_use);
    assert!(c.private);
    a.set_assistant_access(true).unwrap();
    let c = a.connections().unwrap();
    assert!(
        c.items
            .iter()
            .find(|i| i.name.contains("MCP"))
            .unwrap()
            .in_use
    );
    assert!(!c.private);
}

#[test]
fn initialize_agrees_a_protocol_version_and_explains_cents() {
    let a = app();
    for (asked, want) in [
        ("2025-06-18", "2025-06-18"),
        ("2024-11-05", "2024-11-05"),
        ("1999-01-01", fin_app::mcp::PROTOCOLS[0]),
    ] {
        let r = ask(
            &a,
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":asked}}),
        );
        assert_eq!(r["result"]["protocolVersion"], want);
    }
    let r = ask(&a, json!({"jsonrpc":"2.0","id":1,"method":"initialize"}));
    assert_eq!(r["result"]["protocolVersion"], fin_app::mcp::PROTOCOLS[0]);
    assert!(r["result"]["instructions"]
        .as_str()
        .unwrap()
        .contains("cents"));
}

#[test]
fn every_tool_is_marked_read_only_and_local() {
    let r = ask(
        &app(),
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
    );
    for t in r["result"]["tools"].as_array().unwrap() {
        if t["name"].as_str().unwrap().starts_with("propose_") {
            continue; // they store a suggestion for the person to approve (tests/mcp_suggest.rs)
        }
        assert_eq!(t["annotations"]["readOnlyHint"], true, "{}", t["name"]);
        assert_eq!(t["annotations"]["openWorldHint"], false, "{}", t["name"]);
    }
}

#[test]
fn an_unavailable_golden_still_connects_and_explains() {
    use fin_app::mcp::handle_unavailable;
    let why = "Golden has no data yet.";
    let r: Value = serde_json::from_str(
        &handle_unavailable(why, r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#).unwrap(),
    )
    .unwrap();
    assert_eq!(r["result"]["serverInfo"]["name"], "golden");
    let r: Value = serde_json::from_str(
        &handle_unavailable(
            why,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"accounts"}}"#,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(r["result"]["isError"], true);
    assert_eq!(r["result"]["content"][0]["text"], why);
    let mut out = Vec::new();
    fin_app::mcp::serve_unavailable(
        why,
        "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"ping\"}\n".as_bytes(),
        &mut out,
    )
    .unwrap();
    assert!(String::from_utf8(out).unwrap().contains("\"id\":3"));
}

#[test]
fn claude_desktop_config_lives_where_each_os_keeps_it() {
    use fin_app::mcp::claude_config_path;
    use std::path::PathBuf;
    let env = |k: &str| match k {
        "HOME" => Some("/Users/h".to_string()),
        "APPDATA" => Some("C:\\Users\\h\\AppData\\Roaming".to_string()),
        _ => None,
    };
    assert_eq!(
        claude_config_path("macos", env),
        Some(PathBuf::from(
            "/Users/h/Library/Application Support/Claude/claude_desktop_config.json"
        ))
    );
    assert_eq!(
        claude_config_path("windows", env),
        Some(
            PathBuf::from("C:\\Users\\h\\AppData\\Roaming")
                .join("Claude")
                .join("claude_desktop_config.json")
        )
    );
    assert_eq!(claude_config_path("macos", |_| None), None);
}

#[test]
fn adding_golden_keeps_everything_else_in_the_claude_config() {
    use fin_app::mcp::{add_to_claude_config, claude_config_has};
    let exe = "/Applications/Golden.app/Contents/MacOS/Golden";
    let fresh = add_to_claude_config(None, exe).unwrap();
    assert!(claude_config_has(&fresh, exe));
    let existing = r#"{"theme":"dark","mcpServers":{"files":{"command":"npx","args":["fs"]},"golden":{"command":"/old/Golden","args":["--mcp"]}}}"#;
    let merged = add_to_claude_config(Some(existing), exe).unwrap();
    let v: Value = serde_json::from_str(&merged).unwrap();
    assert_eq!(v["theme"], "dark");
    assert_eq!(v["mcpServers"]["files"]["command"], "npx");
    assert_eq!(v["mcpServers"]["golden"]["command"], exe);
    assert!(claude_config_has(&merged, exe));
    assert!(!claude_config_has(existing, exe));
    // Adding twice changes nothing.
    assert_eq!(add_to_claude_config(Some(&merged), exe).unwrap(), merged);
    // Broken or odd files are left alone.
    assert!(add_to_claude_config(Some("{nope"), exe).is_err());
    assert!(add_to_claude_config(Some("[1,2]"), exe).is_err());
    assert!(add_to_claude_config(Some(r#"{"mcpServers":3}"#), exe).is_err());
    assert!(add_to_claude_config(Some("  "), exe).is_ok());
}

#[test]
fn setup_shows_the_command_and_warns_about_running_from_the_disk_image() {
    use fin_app::mcp::assistant_setup;
    let exe = "/Applications/Golden.app/Contents/MacOS/Golden";
    let s = assistant_setup(exe, Some("/c.json"), None);
    assert_eq!(s.command, exe);
    assert_eq!(s.args, vec!["--mcp"]);
    let v: Value = serde_json::from_str(&s.config_json).unwrap();
    assert_eq!(v["mcpServers"]["golden"]["command"], exe);
    assert!(!s.claude_has_golden && s.warning.is_none());
    let done = fin_app::mcp::add_to_claude_config(None, exe).unwrap();
    assert!(assistant_setup(exe, Some("/c.json"), Some(&done)).claude_has_golden);
    assert!(assistant_setup(
        "/Volumes/Golden/Golden.app/Contents/MacOS/Golden",
        None,
        None
    )
    .warning
    .is_some());
    assert!(assistant_setup(
        "/private/var/folders/x/AppTranslocation/y/Golden.app/Contents/MacOS/Golden",
        None,
        None
    )
    .warning
    .is_some());
}

#[test]
fn the_windows_store_build_of_claude_reads_its_packaged_copy() {
    use fin_app::mcp::claude_config_path_with;
    use std::path::PathBuf;
    let env = |k: &str| match k {
        "APPDATA" => Some("C:\\U\\Roaming".to_string()),
        "LOCALAPPDATA" => Some("C:\\U\\Local".to_string()),
        _ => None,
    };
    let pkgs = vec![
        "Microsoft.Foo_8wekyb".to_string(),
        "Claude_pzs8sxrjxfjjc".to_string(),
    ];
    assert_eq!(
        claude_config_path_with("windows", env, &pkgs),
        Some(
            PathBuf::from("C:\\U\\Local")
                .join("Packages")
                .join("Claude_pzs8sxrjxfjjc")
                .join("LocalCache")
                .join("Roaming")
                .join("Claude")
                .join("claude_desktop_config.json")
        )
    );
    // No Claude package: the classic install's folder.
    assert_eq!(
        claude_config_path_with("windows", env, &["Other_1".to_string()]),
        Some(
            PathBuf::from("C:\\U\\Roaming")
                .join("Claude")
                .join("claude_desktop_config.json")
        )
    );
    // Packages are a Windows thing only.
    let mac = |k: &str| (k == "HOME").then(|| "/Users/h".to_string());
    assert_eq!(
        claude_config_path_with("macos", mac, &pkgs),
        Some(PathBuf::from(
            "/Users/h/Library/Application Support/Claude/claude_desktop_config.json"
        ))
    );
}
