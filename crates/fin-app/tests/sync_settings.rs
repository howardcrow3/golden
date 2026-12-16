//! Shared settings merge entry by entry between partners.
use fin_app::App;
use fin_sync::Op;

fn partner() -> App {
    let a = App::in_memory().unwrap();
    a.set_sync_capture(true).unwrap();
    a
}

fn sync(a: &mut App, b: &mut App, t: &mut u64) {
    for _ in 0..4 {
        *t += 10;
        let (out_a, _) = a.sync_round(&[], *t).unwrap();
        let (out_b, _) = b.sync_round(&out_a, *t).unwrap();
        let (more, _) = a.sync_round(&out_b, *t).unwrap();
        if out_b.is_empty() && more.is_empty() {
            return;
        }
        b.sync_round(&more, *t).unwrap();
    }
}

#[test]
fn budgets_set_on_both_computers_are_all_kept() {
    let (mut a, mut b, mut t) = (partner(), partner(), 1_000);
    a.set_budget("Groceries", 60_000).unwrap();
    sync(&mut a, &mut b, &mut t);
    assert_eq!(b.budgets().unwrap().monthly.get("Groceries"), Some(&60_000));
    a.set_budget("Groceries", 65_000).unwrap();
    b.set_budget("Pets", 5_000).unwrap();
    sync(&mut a, &mut b, &mut t);
    for x in [&a, &b] {
        let m = x.budgets().unwrap().monthly;
        assert_eq!(m.get("Groceries"), Some(&65_000));
        assert_eq!(m.get("Pets"), Some(&5_000));
    }
}

#[test]
fn people_added_on_each_computer_both_arrive_and_keep_their_ids() {
    let (mut a, mut b, mut t) = (partner(), partner(), 1_000);
    let mut h = a.household().unwrap();
    h.people.truncate(1);
    h.people[0].name = "Ann".into();
    a.save_household(&h).unwrap();
    sync(&mut a, &mut b, &mut t);
    let ann = b.household().unwrap().people;
    assert_eq!(ann.len(), 1);
    assert_eq!(ann[0].name, "Ann");
    let mut hb = b.household().unwrap();
    let mut bo = hb.people[0].clone();
    bo.id = String::new();
    bo.name = "Bo".into();
    hb.people.push(bo);
    b.save_household(&hb).unwrap();
    let mut ha = a.household().unwrap();
    ha.state = "OR".into();
    a.save_household(&ha).unwrap();
    sync(&mut a, &mut b, &mut t);
    let (pa, pb) = (a.household().unwrap(), b.household().unwrap());
    assert_eq!(pa.people.len(), 2);
    assert_eq!(pa.people[0].id, pb.people[0].id);
    assert_eq!(pa.people[1].id, pb.people[1].id);
    assert_eq!(pa.people[1].name, "Bo");
    assert_eq!(pa.state, "OR");
    assert_eq!(pb.state, "OR");
}

#[test]
fn a_remembered_rule_from_the_partner_categorizes_imports_here() {
    let (mut a, mut b, mut t) = (partner(), partner(), 1_000);
    a.import_statement(
        b"Date,Description,Amount\n11/02/2026,ZEPHYR BAKERY,-12.50\n",
        "Joint",
        "checking",
    )
    .unwrap();
    let id = a.transactions("2026-01-01", "2026-12-31", false).unwrap()[0].id;
    a.set_category(id, "Dining", true).unwrap();
    sync(&mut a, &mut b, &mut t);
    b.import_statement(
        b"Date,Description,Amount\n11/09/2026,ZEPHYR BAKERY,-8.00\n",
        "Card",
        "credit",
    )
    .unwrap();
    let row = b
        .transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .into_iter()
        .find(|t| t.amount_cents == -800)
        .unwrap();
    assert_eq!(row.category.as_deref(), Some("Dining"));
}

#[test]
fn settings_kept_on_this_computer_never_leave_it() {
    let mut a = partner();
    a.db()
        .set_setting("model_endpoint", "http://127.0.0.1:11434")
        .unwrap();
    a.db().set_setting("license_token", "secret").unwrap();
    a.set_budget("Fuel", 100).unwrap();
    let (out, _) = a.sync_round(&[], 1_000).unwrap();
    assert!(out
        .iter()
        .all(|o| o.table != "setting" || o.gid == "budgets"));
    assert!(out.iter().any(|o| o.gid == "budgets"));
    // And a partner can't write one here.
    let mut b = partner();
    let bad = Op::set(
        "setting",
        "license_token",
        "",
        serde_json::json!("stolen"),
        fin_sync::Hlc {
            ms: 1,
            n: 0,
            dev: "f".into(),
        },
    );
    b.sync_round(&[bad], 2_000).unwrap();
    assert_eq!(b.db().get_setting("license_token").unwrap(), None);
}

#[test]
fn turning_sync_on_sends_settings_made_before() {
    let mut a = App::in_memory().unwrap();
    a.set_budget("Fuel", 100).unwrap();
    a.sync_turn_on().unwrap();
    let (out, _) = a.sync_round(&[], 1_000).unwrap();
    let mut b = partner();
    b.sync_round(&out, 1_100).unwrap();
    assert_eq!(b.budgets().unwrap().monthly.get("Fuel"), Some(&100));
}
