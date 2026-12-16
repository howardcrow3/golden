use fin_app::dashboard::{DashboardLayout, WidgetPlace};
use fin_app::App;
use serde_json::{json, Map};

fn place(key: &str, column: u8, hidden: bool) -> WidgetPlace {
    WidgetPlace {
        key: key.into(),
        column,
        hidden,
        settings: Map::new(),
    }
}

#[test]
fn starts_empty_and_round_trips() {
    let a = App::in_memory().unwrap();
    assert!(a.dashboard_layout().unwrap().widgets.is_empty());
    let mut nw = place("net-worth", 0, false);
    nw.settings.insert("range".into(), json!("1y"));
    let l = DashboardLayout {
        version: 1,
        widgets: vec![place("recap", 0, false), nw, place("goals", 1, true)],
    };
    a.save_dashboard_layout(&l).unwrap();
    assert_eq!(a.dashboard_layout().unwrap(), l);
}

#[test]
fn refuses_bad_layouts() {
    let a = App::in_memory().unwrap();
    let bad = |w: Vec<WidgetPlace>| {
        a.save_dashboard_layout(&DashboardLayout {
            version: 1,
            widgets: w,
        })
        .is_err()
    };
    assert!(
        bad(vec![place("a", 0, false), place("a", 1, false)]),
        "duplicate"
    );
    assert!(bad(vec![place("a", 2, false)]), "third column");
    assert!(bad(vec![place("", 0, false)]), "empty key");
    assert!(bad(vec![place("a b", 0, false)]), "odd key");
    assert!(
        bad((0..41).map(|i| place(&format!("w{i}"), 0, false)).collect()),
        "too many"
    );
    let mut big = place("a", 0, false);
    big.settings.insert("x".into(), json!("y".repeat(3000)));
    assert!(bad(vec![big]), "settings too big");
    assert!(
        a.dashboard_layout().unwrap().widgets.is_empty(),
        "nothing saved"
    );
}

#[test]
fn unreadable_saved_layout_falls_back_to_defaults() {
    let a = App::in_memory().unwrap();
    a.save_dashboard_layout(&DashboardLayout {
        version: 1,
        widgets: vec![place("recap", 1, false)],
    })
    .unwrap();
    // A later version of the app may write fields this one doesn't know: they're ignored.
    let back: DashboardLayout =
        serde_json::from_value(json!({"version": 9, "widgets": [{"key": "x", "extra": 1}]}))
            .unwrap();
    assert_eq!(back.widgets[0].column, 0);
}

#[test]
fn layout_is_in_the_backup_file_and_restores() {
    let a = App::in_memory().unwrap();
    let l = DashboardLayout {
        version: 1,
        widgets: vec![place("goals", 1, false)],
    };
    a.save_dashboard_layout(&l).unwrap();
    let json = a.backup_json().unwrap();
    assert!(json.contains("dashboard.layout"));
    let mut b = App::in_memory().unwrap();
    let r = b.restore_backup(&json).unwrap();
    assert!(r
        .settings_restored
        .contains(&"dashboard.layout".to_string()));
    assert_eq!(b.dashboard_layout().unwrap(), l);
}

fn d(y: i32, m: u32, day: u32) -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[test]
fn spending_pace_runs_day_by_day_against_last_month() {
    let mut a = App::in_memory().unwrap();
    a.import_statement(
        "Date,Description,Amount\n10/03/2026,RENT PAYMENT LANDLORD,-1500.00\n10/20/2026,POS DEBIT STORE,-200.00\n11/01/2026,ACME PAYROLL,5000.00\n11/02/2026,POS DEBIT STORE,-40.00\n11/05/2026,POS DEBIT CAFE,-10.00\n11/05/2026,TRANSFER TO SAVINGS,-1000.00\n"
            .as_bytes(),
        "Checking",
        "checking",
    )
    .unwrap();
    a.import_statement(
        "Date,Description,Amount\n11/05/2026,TRANSFER FROM CHECKING,1000.00\n".as_bytes(),
        "Savings",
        "savings",
    )
    .unwrap();
    let p = a.spending_pace(d(2026, 11, 6)).unwrap();
    assert_eq!(p.this_month, "2026-11-01");
    assert_eq!(p.last_month, "2026-10-01");
    assert_eq!(
        p.this_days,
        vec![0, 4_000, 4_000, 4_000, 5_000, 5_000],
        "income and transfers left out"
    );
    assert_eq!(p.last_days.len(), 31);
    assert_eq!(p.last_same_day, 150_000);
    assert_eq!(p.last_total, 170_000);
    assert_eq!(p.this_total, 5_000);
    // Short months: the 31st compares with the last day of a 30-day month.
    let q = a.spending_pace(d(2026, 12, 31)).unwrap();
    assert_eq!(q.last_days.len(), 30);
    assert_eq!(q.last_same_day, 5_000);
}
