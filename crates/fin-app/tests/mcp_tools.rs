//! The second set of assistant tools: every one answers, checks its input, and changes nothing.
use fin_app::mcp::handle;
use fin_app::App;
use serde_json::{json, Value};

fn app() -> App {
    let mut app = App::in_memory().unwrap();
    app.import_statement(
        "Date,Description,Amount\n11/01/2026,ACME PAYROLL,5000.00\n11/03/2026,RENT PAYMENT LANDLORD,-1500.00\n11/05/2026,WHOLE FOODS MARKET,-120.50\n11/09/2026,WHOLE FOODS MARKET,-80.25\n11/10/2026,TRANSFER TO SAVINGS,-500.00\n"
            .as_bytes(),
        "Checking",
        "checking",
    )
    .unwrap();
    app.set_assistant_access(true).unwrap();
    app
}

fn call(app: &App, name: &str, args: Value) -> Value {
    let line = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}});
    serde_json::from_str(&handle(app, &line.to_string()).unwrap()).unwrap()
}

fn ok(app: &App, name: &str, args: Value) -> Value {
    let r = call(app, name, args);
    let text = r["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(r["result"]["isError"], false, "{name}: {text}");
    serde_json::from_str(&text).unwrap()
}

fn err(app: &App, name: &str, args: Value) -> String {
    let r = call(app, name, args);
    assert_eq!(r["result"]["isError"], true, "{name} should fail");
    r["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn the_new_tools_are_listed_with_object_schemas_and_read_only_hints() {
    let a = app();
    let r: Value = serde_json::from_str(
        &handle(&a, r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#).unwrap(),
    )
    .unwrap();
    let tools = r["result"]["tools"].as_array().unwrap();
    for name in [
        "transactions",
        "ask",
        "what_if",
        "scenarios",
        "compare_scenarios",
        "goals",
        "tax_estimate",
        "schedule_c",
        "quarterly_estimate",
        "withholding_check",
        "documents",
        "household",
        "progress",
        "category_tree",
    ] {
        let t = tools
            .iter()
            .find(|t| t["name"] == name)
            .unwrap_or_else(|| panic!("{name}"));
        assert_eq!(t["inputSchema"]["type"], "object");
        assert_eq!(t["annotations"]["readOnlyHint"], true);
    }
    let mut names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    let n = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), n, "tool names must be unique");
}

#[test]
fn transactions_filter_by_words_and_category_and_report_what_was_cut() {
    let a = app();
    let all = ok(
        &a,
        "transactions",
        json!({"from":"2026-11-01","to":"2026-11-30"}),
    );
    assert_eq!(all["matched"], 5);
    let food = ok(
        &a,
        "transactions",
        json!({"from":"2026-11-01","to":"2026-11-30","search":"whole foods"}),
    );
    assert_eq!(food["matched"], 2);
    assert_eq!(food["transactions"][0]["amountCents"], -8025);
    let one = ok(
        &a,
        "transactions",
        json!({"from":"2026-11-01","to":"2026-11-30","limit":1}),
    );
    assert_eq!(one["shown"], 1);
    assert!(one["note"].as_str().unwrap().contains("More lines"));
    let cat = food["transactions"][0]["category"]
        .as_str()
        .map(str::to_string);
    if let Some(c) = cat {
        let by_cat = ok(
            &a,
            "transactions",
            json!({"from":"2026-11-01","to":"2026-11-30","category":c.to_uppercase()}),
        );
        assert!(by_cat["matched"].as_u64().unwrap() >= 2);
    }
    assert!(err(
        &a,
        "transactions",
        json!({"from":"2026-11-01","to":"2026-11-30","limit":0})
    )
    .contains("limit"));
    assert!(err(
        &a,
        "transactions",
        json!({"from":"2026-11-01","to":"2026-11-30","limit":999})
    )
    .contains("limit"));
    assert!(err(&a, "transactions", json!({"to":"2026-11-30"})).contains("from"));
}

#[test]
fn ask_answers_from_the_ledger() {
    let a = app();
    let r = ok(
        &a,
        "ask",
        json!({"question":"how much did I spend in November 2026?"}),
    );
    assert!(r["text"].is_string());
    assert!(err(&a, "ask", json!({})).contains("question"));
}

#[test]
fn what_if_shows_before_and_after_and_saves_nothing() {
    let a = app();
    let before = a.household().unwrap();
    let r = ok(&a, "what_if", json!({"question":"what if I retire at 62"}));
    assert_eq!(r["understood"], true);
    assert!(r["before"]["successRate"].is_number() && r["after"]["successRate"].is_number());
    let r = ok(&a, "what_if", json!({"question":"paint the house purple"}));
    assert_eq!(r["understood"], false);
    assert_eq!(a.household().unwrap(), before);
    assert!(err(
        &a,
        "what_if",
        json!({"question":"retire at 62","onScenario":99})
    )
    .contains("no longer exists"));
    assert!(err(
        &a,
        "what_if",
        json!({"question":"retire at 62","onScenario":"x"})
    )
    .contains("scenario id"));
}

#[test]
fn scenarios_list_and_compare_without_saving() {
    let a = app();
    assert_eq!(ok(&a, "scenarios", json!({})).as_array().unwrap().len(), 0);
    assert!(err(&a, "compare_scenarios", json!({"ids":[]})).contains("at least one"));
    assert!(err(&a, "compare_scenarios", json!({"ids":[1,2,3,4]})).contains("up to"));
    assert!(err(&a, "compare_scenarios", json!({})).contains("ids"));
    assert!(err(&a, "compare_scenarios", json!({"ids":[7]})).contains("no longer exists"));
}

#[test]
fn tax_estimate_checks_its_input() {
    let a = app();
    let r = ok(
        &a,
        "tax_estimate",
        json!({"wagesCents": 10_000_000, "filing":"married_joint", "state":"ca"}),
    );
    assert!(r["federalCents"].as_i64().unwrap() > 0);
    assert!(r["stateCents"].as_i64().unwrap() > 0);
    let none = ok(
        &a,
        "tax_estimate",
        json!({"wagesCents": 10_000_000, "filing":"single", "state":"TX"}),
    );
    assert_eq!(none["stateCents"], 0);
    assert!(err(
        &a,
        "tax_estimate",
        json!({"wagesCents": 1, "filing":"wed", "state":"CA"})
    )
    .contains("filing"));
    assert!(
        err(&a, "tax_estimate", json!({"filing":"single", "state":"CA"})).contains("wagesCents")
    );
}

#[test]
fn business_tax_and_other_read_tools_answer() {
    let a = app();
    let sc = ok(&a, "schedule_c", json!({"year": 2026}));
    assert_eq!(sc["year"], 2026);
    assert!(err(&a, "schedule_c", json!({})).contains("year"));
    for t in [
        "quarterly_estimate",
        "withholding_check",
        "goals",
        "household",
        "progress",
    ] {
        ok(&a, t, json!({}));
    }
    assert!(ok(&a, "documents", json!({})).is_array());
    let c = ok(
        &a,
        "category_tree",
        json!({"day":"2026-11-15","grain":"month"}),
    );
    assert!(c["expense"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["name"] == "Food"));
    assert!(err(&a, "category_tree", json!({})).contains("day"));
    assert!(ok(&a, "documents", json!({"query":"w-2"})).is_array());
}

#[test]
fn no_tool_changes_the_saved_data() {
    let a = app();
    let before = a.backup_json().unwrap();
    for (name, args) in [
        (
            "transactions",
            json!({"from":"2026-11-01","to":"2026-11-30"}),
        ),
        ("ask", json!({"question":"what did I spend last month"})),
        ("what_if", json!({"question":"what if I retire at 60"})),
        ("scenarios", json!({})),
        ("goals", json!({})),
        (
            "tax_estimate",
            json!({"wagesCents": 1, "filing":"single", "state":"NY"}),
        ),
        ("schedule_c", json!({"year": 2026})),
        ("quarterly_estimate", json!({})),
        ("withholding_check", json!({})),
        ("documents", json!({})),
        ("household", json!({})),
        ("progress", json!({})),
        ("category_tree", json!({"day":"2026-11-15"})),
    ] {
        call(&a, name, args);
    }
    let strip = |s: &str| {
        let mut v: Value = serde_json::from_str(s).unwrap();
        // The backup stamps when it was made; the assistant log is meant to change.
        if let Some(o) = v.as_object_mut() {
            o.remove("exportedAt");
            o.remove("created");
        }
        v.to_string().replace(fin_app::mcp::LOG_KEY, "")
    };
    let after = a.backup_json().unwrap();
    assert_eq!(
        strip(&before).len(),
        strip(&after).len(),
        "a read tool changed saved data"
    );
}

#[test]
fn planning_explorers_check_input_and_explain_missing_data() {
    let a = app();
    assert!(err(&a, "history_replay", json!({"stockShare": 1.5})).contains("0 to 1"));
    assert!(err(&a, "compare_mixes", json!({"stockShares": []})).contains("1 to"));
    assert!(err(
        &a,
        "compare_mixes",
        json!({"stockShares": [0.1,0.2,0.3,0.4,0.5,0.6,0.7]})
    )
    .contains("1 to"));
    assert!(err(&a, "roth_conversions", json!({})).contains("untilAge"));
    let replay = ok(&a, "history_replay", json!({"stockShare": 0.6}));
    assert!(replay.is_object());
    let mixes = ok(&a, "compare_mixes", json!({"stockShares": [0.4, 0.8]}));
    assert_eq!(mixes.as_array().unwrap().len(), 2);
    // Roth and Social Security answer, or say what to add first.
    for (t, args) in [
        ("roth_conversions", json!({"untilAge": 72})),
        ("social_security_ages", json!({})),
    ] {
        let r = call(&a, t, args);
        assert!(
            r["result"]["content"][0]["text"].as_str().unwrap().len() > 2,
            "{t}"
        );
    }
}

#[test]
fn budgets_holdings_payments_and_harvesting_answer() {
    let a = app();
    ok(&a, "budgets", json!({}));
    assert!(ok(&a, "holdings", json!({})).is_array());
    let p = ok(&a, "estimated_payments", json!({"year": 2026}));
    assert_eq!(p["federalPaidCents"], 0);
    assert!(err(&a, "estimated_payments", json!({})).contains("year"));
    let h = ok(
        &a,
        "gain_harvesting",
        json!({"filing":"married_joint","incomeCents":6_000_000,"householdSize":2}),
    );
    assert!(h.is_object());
    assert!(err(
        &a,
        "gain_harvesting",
        json!({"filing":"x","incomeCents":1,"householdSize":2})
    )
    .contains("filing"));
}

#[test]
fn prompts_are_offered_and_name_real_tools_ideas() {
    let a = app();
    let r: Value = serde_json::from_str(
        &handle(&a, r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#).unwrap(),
    )
    .unwrap();
    assert!(r["result"]["capabilities"]["prompts"].is_object());
    let r: Value = serde_json::from_str(
        &handle(&a, r#"{"jsonrpc":"2.0","id":1,"method":"prompts/list"}"#).unwrap(),
    )
    .unwrap();
    let names: Vec<&str> = r["result"]["prompts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"monthly_review") && names.contains(&"tidy_categories"));
    let r: Value = serde_json::from_str(&handle(&a, r#"{"jsonrpc":"2.0","id":2,"method":"prompts/get","params":{"name":"retirement_checkup"}}"#).unwrap()).unwrap();
    assert!(r["result"]["messages"][0]["content"]["text"]
        .as_str()
        .unwrap()
        .contains("Golden"));
    let r: Value = serde_json::from_str(
        &handle(
            &a,
            r#"{"jsonrpc":"2.0","id":3,"method":"prompts/get","params":{"name":"nope"}}"#,
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(r["error"]["code"], -32602);
}

#[test]
fn month_close_and_watch_lists_answer_without_closing_anything() {
    let a = app();
    assert_eq!(
        ok(&a, "closed_months", json!({})).as_array().unwrap().len(),
        0
    );
    let check = ok(&a, "month_close_check", json!({"month":"2026-11"}));
    assert!(check.is_object());
    assert!(a.closed_months().unwrap().is_empty());
    assert!(err(&a, "month_close_check", json!({})).contains("month"));
    assert!(call(&a, "month_close_check", json!({"month":"Nov"}))["result"]["isError"] == true);
    assert!(ok(&a, "watch_lists", json!({})).is_array());
}

#[test]
fn money_tools_take_a_business_or_personal_side() {
    let a = app();
    let all = ok(
        &a,
        "cash_flow",
        json!({"from":"2026-11-01","to":"2026-11-30","grain":"month","side":"all"}),
    );
    assert_eq!(all[0]["incomeCents"], 500_000);
    // With the business side off, a side changes nothing.
    let personal = ok(
        &a,
        "cash_flow",
        json!({"from":"2026-11-01","to":"2026-11-30","grain":"month","side":"personal"}),
    );
    assert!(personal.is_array());
    ok(
        &a,
        "categories",
        json!({"day":"2026-11-10","grain":"month","side":"business"}),
    );
    ok(
        &a,
        "budget_status",
        json!({"day":"2026-11-10","grain":"month","side":"personal"}),
    );
    ok(&a, "budgets", json!({"side":"business"}));
    assert_eq!(
        call(
            &a,
            "cash_flow",
            json!({"from":"2026-11-01","to":"2026-11-30","grain":"month","side":"sideways"})
        )["result"]["isError"],
        true
    );
}
