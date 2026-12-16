use fin_app::App;

#[test]
fn private_by_default_and_lists_every_outside_service() {
    let app = App::in_memory().unwrap();
    let c = app.connections().unwrap();
    assert!(c.private);
    // Only the anonymous usage statistics and the update check are on by default, and neither holds any of your data.
    let on: Vec<_> = c
        .items
        .iter()
        .filter(|i| i.in_use)
        .map(|i| i.name.as_str())
        .collect();
    assert_eq!(on, ["Anonymous usage statistics", "Update check"]);
    let names: Vec<_> = c.items.iter().map(|i| i.name.as_str()).collect();
    assert!(names.iter().any(|n| n.contains("download")));
    assert!(names.iter().any(|n| n.contains("Plaid")));
    assert!(names.iter().any(|n| n.contains("feedback")));
    assert!(c
        .items
        .iter()
        .all(|i| !i.sends.is_empty() && !i.when.is_empty()));
}

#[test]
fn a_local_model_address_is_in_use_but_stays_private() {
    let mut app = App::in_memory().unwrap();
    app.set_model("http://127.0.0.1:11434/api/generate", "llama3")
        .unwrap();
    let c = app.connections().unwrap();
    let local = c.items.iter().find(|i| i.host == "this computer").unwrap();
    assert!(local.in_use);
    assert!(c.private, "a model on this computer sends nothing out");
}

#[test]
fn a_linked_bank_makes_the_plaid_connection_in_use_and_not_private() {
    let app = App::in_memory().unwrap();
    app.db()
        .set_setting(
            "bank.items",
            r#"[{"itemId":"i","institution":"Chase","cursor":"","status":"active"}]"#,
        )
        .unwrap();
    let c = app.connections().unwrap();
    let plaid = c.items.iter().find(|i| i.name.contains("Plaid")).unwrap();
    assert!(plaid.in_use);
    assert!(!c.private);
}

#[test]
fn a_paused_bank_is_not_in_use() {
    let app = App::in_memory().unwrap();
    app.db()
        .set_setting(
            "bank.items",
            r#"[{"itemId":"i","institution":"Chase","cursor":"","status":"paused"}]"#,
        )
        .unwrap();
    assert!(app.connections().unwrap().private);
}

#[test]
fn the_update_check_can_be_turned_off_and_never_ends_private_mode() {
    let app = App::in_memory().unwrap();
    let find = |app: &App| {
        let c = app.connections().unwrap();
        let u = c
            .items
            .iter()
            .find(|i| i.name == "Update check")
            .cloned()
            .unwrap();
        (u, c.private)
    };
    let (u, private) = find(&app);
    assert!(u.in_use && private);
    assert_eq!(u.host, "updates.turtlebox.studio");
    app.set_update_auto_check(false).unwrap();
    let (u, private) = find(&app);
    assert!(!u.in_use && private);
}

#[test]
fn household_sync_is_listed_and_ends_private_mode_while_on() {
    let app = fin_app::App::in_memory().unwrap();
    let c = app.connections().unwrap();
    let hh = c.items.iter().find(|i| i.name == "Household sync").unwrap();
    assert!(!hh.in_use);
    let dir = tempfile::tempdir().unwrap();
    app.sync_create_household(dir.path(), chrono::Local::now().date_naive())
        .unwrap();
    let c = app.connections().unwrap();
    let hh = c.items.iter().find(|i| i.name == "Household sync").unwrap();
    assert!(hh.in_use);
    assert!(hh.host.contains("Golden Household"));
    assert!(!c.private);
}
