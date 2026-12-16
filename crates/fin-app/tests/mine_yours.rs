//! Mine, yours and ours figures and each partner's own budgets.
use fin_app::App;
use fin_core::NaiveDate;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

const CSV: &str = "Date,Description,Amount\n10/01/2026,ACME PAYROLL,5000.00\n10/06/2026,COSTCO,-300.00\n10/07/2026,BOOKSHOP,-20.00\n11/07/2026,BOOKSHOP,-30.00\n";

fn couple() -> (App, String, String) {
    let mut app = App::in_memory().unwrap().with_clock(|| d(2026, 11, 16));
    app.import_statement(CSV.as_bytes(), "Checking", "checking")
        .unwrap();
    let mut h = app.household().unwrap();
    h.people[0].name = "Ana".into();
    let mut ben = h.people[0].clone();
    ben.id = String::new();
    ben.name = "Ben".into();
    h.people.push(ben);
    app.save_household(&h).unwrap();
    let h = app.household().unwrap();
    (app, h.people[0].id.clone(), h.people[1].id.clone())
}

#[test]
fn each_owners_figures_add_up_to_the_household() {
    let (app, _ana, ben) = couple();
    for t in app.transactions("2026-01-01", "2026-12-31", false).unwrap() {
        if t.payee.contains("BOOKSHOP") {
            app.set_txn_owner(t.id, Some(&ben)).unwrap();
        }
    }
    let m = app.mine_yours_ours("2026-10-01", "2026-11-30").unwrap();
    assert_eq!(m.months, 2);
    let labels: Vec<_> = m.owners.iter().map(|o| o.split.label.as_str()).collect();
    assert_eq!(labels, ["Ana", "Ben", "Joint"]);
    let ben_v = &m.owners[1];
    assert_eq!(ben_v.split.spending_cents, 5_000);
    let joint = &m.owners[2];
    assert_eq!(joint.split.spending_cents, 30_000);
    assert_eq!(joint.split.income_cents, 500_000);
    let total: i64 = m.owners.iter().map(|o| o.split.spending_cents).sum();
    assert_eq!(total, 35_000);
}

#[test]
fn a_partners_own_budget_compares_with_their_own_spending() {
    let (app, _ana, ben) = couple();
    for t in app.transactions("2026-01-01", "2026-12-31", false).unwrap() {
        if t.payee.contains("BOOKSHOP") {
            app.set_txn_owner(t.id, Some(&ben)).unwrap();
        }
    }
    let cat = app
        .transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .into_iter()
        .find(|t| t.payee.contains("BOOKSHOP"))
        .unwrap()
        .category
        .unwrap_or_else(|| "Uncategorized".into());
    app.set_owner_budget(&ben, &cat, Some(4_000)).unwrap();
    let m = app.mine_yours_ours("2026-10-01", "2026-11-30").unwrap();
    let b = &m.owners[1].budgets;
    assert_eq!(b.len(), 1);
    assert_eq!(b[0].budget_cents, 8_000);
    assert_eq!(b[0].spent_cents, 5_000);
    assert!(app.set_owner_budget("nobody", &cat, Some(1)).is_err());
    assert!(app.set_owner_budget(&ben, &cat, Some(-1)).is_err());
    app.set_owner_budget(&ben, &cat, None).unwrap();
    assert!(app
        .mine_yours_ours("2026-10-01", "2026-11-30")
        .unwrap()
        .owners[1]
        .budgets
        .is_empty());
}
