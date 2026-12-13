use fin_app::account_groups::UNGROUPED;
use fin_app::App;

fn app() -> App {
    let mut app = App::in_memory().unwrap();
    for (csv, name, kind) in [
        (
            "Date,Description,Amount\n01/01/2026,PAYROLL,3000.00\n",
            "Checking",
            "checking",
        ),
        (
            "Date,Description,Amount\n01/02/2026,DEPOSIT,500.00\n",
            "Kid savings",
            "savings",
        ),
        (
            "Date,Description,Amount\n01/03/2026,DEPOSIT,800.00\n",
            "529 plan",
            "investment",
        ),
        (
            "Date,Description,Amount\n01/06/2026,STORE,-200.00\n",
            "Visa",
            "credit",
        ),
    ] {
        app.import_statement(csv.as_bytes(), name, kind).unwrap();
    }
    app
}

fn id(a: &App, name: &str) -> i64 {
    a.accounts()
        .unwrap()
        .iter()
        .find(|x| x.name == name)
        .unwrap()
        .id
}

#[test]
fn groups_subtotal_the_balance_sheet_without_counting_twice() {
    let a = app();
    a.set_account_group(id(&a, "Kid savings"), Some("Kids"))
        .unwrap();
    // Another case joins the same group.
    a.set_account_group(id(&a, "529 plan"), Some("kids"))
        .unwrap();
    a.set_account_group(id(&a, "Visa"), Some("Everyday"))
        .unwrap();
    a.set_account_group(id(&a, "Checking"), Some("Everyday"))
        .unwrap();
    let s = a.balance_sheet().unwrap();
    let names: Vec<&str> = s.groups.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["Everyday", "Kids"]);
    let kids = &s.groups[1];
    assert_eq!(kids.net_cents, 130_000);
    assert_eq!(kids.accounts.len(), 2);
    let everyday = &s.groups[0];
    assert_eq!(everyday.assets_cents, 300_000);
    assert_eq!(everyday.debts_cents, 20_000);
    assert_eq!(everyday.net_cents, 280_000);
    // Group nets add up to net worth: each account is in one group only.
    assert_eq!(
        s.groups.iter().map(|g| g.net_cents).sum::<i64>(),
        s.net_worth_cents
    );
    assert_eq!(a.account_group_names().unwrap(), ["Everyday", "Kids"]);
}

#[test]
fn ungrouped_accounts_are_listed_last_and_no_groups_means_no_subtotals() {
    let a = app();
    assert!(a.balance_sheet().unwrap().groups.is_empty());
    a.set_account_group(id(&a, "Kid savings"), Some("Kids"))
        .unwrap();
    let s = a.balance_sheet().unwrap();
    assert_eq!(s.groups.last().unwrap().name, UNGROUPED);
    assert_eq!(
        s.groups.iter().map(|g| g.net_cents).sum::<i64>(),
        s.net_worth_cents
    );
    // Taking it out again removes the subtotals.
    a.set_account_group(id(&a, "Kid savings"), Some("  "))
        .unwrap();
    assert!(a.balance_sheet().unwrap().groups.is_empty());
    assert!(a.accounts().unwrap().iter().all(|x| x.group.is_none()));
}

#[test]
fn bad_groups_are_refused() {
    let a = app();
    assert!(a.set_account_group(9999, Some("Kids")).is_err());
    let long = "x".repeat(41);
    assert!(a.set_account_group(id(&a, "Visa"), Some(&long)).is_err());
    assert!(a
        .set_account_group(id(&a, "Visa"), Some(UNGROUPED))
        .is_err());
}

#[test]
fn accounts_in_a_group_are_found_by_name() {
    let a = app();
    let k = id(&a, "Kid savings");
    a.set_account_group(k, Some("Kids")).unwrap();
    assert_eq!(a.accounts_in_group("KIDS").unwrap(), vec![k]);
    assert_eq!(
        a.accounts()
            .unwrap()
            .iter()
            .find(|x| x.id == k)
            .unwrap()
            .group
            .as_deref(),
        Some("Kids")
    );
}
