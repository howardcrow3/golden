use fin_app::transactions::TxnRow;
use fin_app::App;
use fin_core::NaiveDate;
use fin_ledger::rules::Direction;
use fin_ledger::smart_rules::{
    Actions, Conditions, MerchantCondition, Share, SmartRule, TextMatch,
};

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

const OCT: &str = "Date,Description,Amount\n\
10/01/2026,ACME PAYROLL,5000.00\n\
10/03/2026,COSTCO WHSE #123,-45.00\n\
10/05/2026,COSTCO WHSE #123,-320.00\n\
10/07/2026,VENMO PAYMENT 8812,-60.00\n\
10/09/2026,VERIZON WIRELESS,-100.00\n";

fn app() -> App {
    let mut a = App::in_memory().unwrap().with_clock(|| d(2026, 11, 16));
    a.import_statement(OCT.as_bytes(), "Checking", "checking")
        .unwrap();
    a
}

fn rows(a: &App) -> Vec<TxnRow> {
    a.transactions("2026-01-01", "2026-12-31", false).unwrap()
}

fn find(a: &App, payee: &str, cents: i64) -> TxnRow {
    rows(a)
        .into_iter()
        .find(|r| r.payee.contains(payee) && r.amount_cents == cents)
        .unwrap()
}

fn merchant(text: &str) -> Conditions {
    Conditions {
        merchant: Some(MerchantCondition {
            how: TextMatch::Contains,
            text: text.into(),
        }),
        ..Default::default()
    }
}

fn rule(when: Conditions, then: Actions) -> SmartRule {
    SmartRule {
        id: 0,
        name: String::new(),
        enabled: true,
        when,
        then,
    }
}

fn spending(a: &App) -> i64 {
    a.cash_flow(d(2026, 10, 1), d(2026, 10, 31), "month")
        .unwrap()[0]
        .spending_cents
}

fn big_costco() -> SmartRule {
    rule(
        Conditions {
            direction: Some(Direction::Out),
            min_cents: Some(20_000),
            ..merchant("costco")
        },
        Actions {
            category: Some("Household".into()),
            rename: Some("Costco".into()),
            add_tags: vec!["Bulk".into()],
            ..Default::default()
        },
    )
}

#[test]
fn preview_changes_nothing_and_apply_changes_only_matches() {
    let mut a = app();
    let saved = a.save_smart_rule(big_costco()).unwrap();
    assert!(saved.rule.id > 0);
    assert!(saved.summary.contains("amount at least $200.00"));
    let p = a.preview_smart_rule(&saved.rule).unwrap();
    assert_eq!((p.matched, p.would_change, p.closed), (1, 1, 0));
    assert!(p.lines[0].changes.iter().any(|c| c.contains("→ Household")));
    assert!(p.lines[0].changes.iter().any(|c| c == "Name: Costco"));
    assert!(p.lines[0].changes.iter().any(|c| c == "Tags: +Bulk"));
    // Saving and previewing did not touch existing lines.
    assert_eq!(find(&a, "COSTCO", -32_000).merchant, None);

    assert_eq!(a.apply_smart_rule(saved.rule.id).unwrap(), 1);
    let big = find(&a, "COSTCO", -32_000);
    assert_eq!(big.category.as_deref(), Some("Household"));
    assert_eq!(big.merchant.as_deref(), Some("Costco"));
    assert_eq!(big.tags, vec!["bulk"]);
    let small = find(&a, "COSTCO", -4_500);
    assert_ne!(small.category.as_deref(), Some("Household"));
    assert_eq!(small.merchant, None);
    // Applying again changes nothing more.
    assert_eq!(a.apply_smart_rule(saved.rule.id).unwrap(), 0);
    let p = a.preview_smart_rule(&saved.rule).unwrap();
    assert_eq!((p.matched, p.would_change), (1, 0));
}

#[test]
fn rules_run_on_new_imports_but_not_old_lines() {
    let mut a = app();
    a.save_smart_rule(big_costco()).unwrap();
    assert_eq!(
        find(&a, "COSTCO", -32_000).merchant,
        None,
        "old line untouched"
    );
    a.import_statement(
        b"Date,Description,Amount\n11/02/2026,COSTCO WHSE #123,-250.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let new = find(&a, "COSTCO", -25_000);
    assert_eq!(new.merchant.as_deref(), Some("Costco"));
    assert_eq!(new.category.as_deref(), Some("Household"));
    assert_eq!(find(&a, "COSTCO", -32_000).merchant, None);
}

#[test]
fn hidden_lines_leave_spending_but_stay_in_the_balance() {
    let mut a = app();
    let before_spend = spending(&a);
    let before_balance = a.accounts().unwrap()[0].balance_cents;
    let r = a
        .save_smart_rule(rule(
            merchant("venmo"),
            Actions {
                hide: true,
                ..Default::default()
            },
        ))
        .unwrap();
    assert_eq!(a.apply_smart_rule(r.rule.id).unwrap(), 1);
    assert!(find(&a, "VENMO", -6_000).hidden);
    assert_eq!(spending(&a), before_spend - 6_000);
    assert_eq!(a.accounts().unwrap()[0].balance_cents, before_balance);
    // Bring it back by hand.
    let id = find(&a, "VENMO", -6_000).id;
    a.set_hidden(id, false).unwrap();
    assert_eq!(spending(&a), before_spend);
}

#[test]
fn a_split_rule_splits_to_the_cent_and_never_resplits() {
    let mut a = app();
    let r = a
        .save_smart_rule(rule(
            merchant("verizon"),
            Actions {
                split: vec![
                    Share {
                        category: "Phone".into(),
                        basis_points: 3_333,
                        side: None,
                    },
                    Share {
                        category: "Business phone".into(),
                        basis_points: 6_667,
                        side: Some("business".into()),
                    },
                ],
                ..Default::default()
            },
        ))
        .unwrap();
    let before = spending(&a);
    assert_eq!(a.apply_smart_rule(r.rule.id).unwrap(), 1);
    let v = find(&a, "VERIZON", -10_000);
    assert_eq!(v.splits.len(), 2);
    assert_eq!(v.splits.iter().map(|p| p.cents).sum::<i64>(), -10_000);
    assert_eq!(spending(&a), before, "a split never changes the total");
    assert_eq!(a.apply_smart_rule(r.rule.id).unwrap(), 0);
}

#[test]
fn side_from_a_rule_sticks() {
    let mut a = app();
    a.set_business_enabled(true).unwrap();
    let r = a
        .save_smart_rule(rule(
            merchant("costco"),
            Actions {
                side: Some("business".into()),
                ..Default::default()
            },
        ))
        .unwrap();
    assert_eq!(a.apply_smart_rule(r.rule.id).unwrap(), 2);
    assert!(rows(&a)
        .iter()
        .filter(|t| t.payee.contains("COSTCO"))
        .all(|t| t.side == "business"));
    // Another import (which re-runs remembered merchant sides) leaves them on business.
    a.import_statement(
        b"Date,Description,Amount\n11/04/2026,CAFE,-5.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    assert!(rows(&a)
        .iter()
        .filter(|t| t.payee.contains("COSTCO"))
        .all(|t| t.side == "business"));
}

#[test]
fn closed_months_and_transfers_are_left_alone() {
    let mut a = app();
    let r = a
        .save_smart_rule(rule(
            Conditions {
                direction: Some(Direction::Out),
                ..Default::default()
            },
            Actions {
                add_tags: vec!["seen".into()],
                ..Default::default()
            },
        ))
        .unwrap();
    let venmo = find(&a, "VENMO", -6_000).id;
    a.set_category(venmo, "Transfer", false).unwrap();
    a.close_month("2026-10").unwrap_or_else(|e| panic!("{e}"));
    let p = a.preview_smart_rule(&r.rule).unwrap();
    assert_eq!(p.would_change, 0);
    assert_eq!(
        p.closed, 3,
        "Costco x2 and Verizon; the transfer is skipped"
    );
    assert_eq!(a.apply_smart_rule(r.rule.id).unwrap(), 0);
}

#[test]
fn bad_rules_are_refused_and_order_can_change() {
    let mut a = app();
    assert!(a
        .save_smart_rule(rule(Conditions::default(), Actions::default()))
        .is_err());
    let one = a.save_smart_rule(big_costco()).unwrap().rule.id;
    let two = a
        .save_smart_rule(rule(
            merchant("venmo"),
            Actions {
                hide: true,
                ..Default::default()
            },
        ))
        .unwrap()
        .rule
        .id;
    let ids =
        |a: &App| -> Vec<i64> { a.smart_rules().unwrap().iter().map(|r| r.rule.id).collect() };
    assert_eq!(ids(&a), vec![one, two]);
    a.move_smart_rule(two, true).unwrap();
    assert_eq!(ids(&a), vec![two, one]);
    a.move_smart_rule(two, true).unwrap();
    assert_eq!(ids(&a), vec![two, one], "already first");
    a.delete_smart_rule(two).unwrap();
    assert_eq!(ids(&a), vec![one]);
    assert!(a.delete_smart_rule(two).is_err());
}

#[test]
fn backup_keeps_rules_names_and_hidden_lines() {
    let mut a = app();
    let r = a.save_smart_rule(big_costco()).unwrap();
    a.apply_smart_rule(r.rule.id).unwrap();
    let venmo = find(&a, "VENMO", -6_000).id;
    a.set_hidden(venmo, true).unwrap();
    let text = a.backup_json().unwrap();

    let mut fresh = App::in_memory().unwrap().with_clock(|| d(2026, 11, 16));
    fresh.restore_backup(&text).unwrap();
    assert_eq!(fresh.smart_rules().unwrap().len(), 1);
    assert_eq!(
        find(&fresh, "COSTCO", -32_000).merchant.as_deref(),
        Some("Costco")
    );
    assert!(find(&fresh, "VENMO", -6_000).hidden);
    assert_eq!(spending(&fresh), spending(&a));
    // Restored rules wait for new lines; they don't sweep the restored ones.
    assert_eq!(find(&fresh, "COSTCO", -4_500).merchant, None);
}

#[test]
fn a_rule_counts_transfers_toward_a_goal_once() {
    use fin_app::goals::Goal;
    let mut a = App::in_memory().unwrap().with_clock(|| d(2026, 11, 16));
    a.import_statement(
        "Date,Description,Amount\n10/01/2026,ACME PAYROLL,5000.00\n10/02/2026,ALLY BANK TRANSFER,-500.00\n11/02/2026,ALLY BANK TRANSFER,-500.00\n10/20/2026,MAUI AIRLINES,-200.00\n"
            .as_bytes(),
        "Checking",
        "checking",
    )
    .unwrap();
    a.set_goal(Goal {
        name: "Trip".into(),
        target_cents: 500_000,
        ..Default::default()
    })
    .unwrap();
    let id = a.goals().unwrap()[0].id.clone();
    let mut r = rule(
        merchant("ally bank"),
        Actions {
            goal: Some(id.clone()),
            ..Default::default()
        },
    );
    // Transfer lines are open to a goal link even though other actions leave them alone.
    for t in rows(&a).iter().filter(|t| t.payee.contains("ALLY")) {
        a.set_category(t.id, "Transfer", false).unwrap();
    }
    let p = a.preview_smart_rule(&r).unwrap();
    assert_eq!(p.would_change, 2);
    assert_eq!(p.lines[0].changes, ["Counts toward a goal"]);
    let saved = a.save_smart_rule(r.clone()).unwrap();
    assert_eq!(a.apply_smart_rule(saved.rule.id).unwrap(), 2);
    let g = &a.goals().unwrap()[0];
    assert_eq!(
        (g.saved_cents, g.rule_lines, g.rule_cents),
        (100_000, 2, 100_000)
    );
    // Spending counted toward the goal lowers it, unless spending doesn't count.
    r.when = merchant("maui");
    let s2 = a.save_smart_rule(r).unwrap();
    a.apply_smart_rule(s2.rule.id).unwrap();
    assert_eq!(a.goals().unwrap()[0].saved_cents, 80_000);
    a.set_goal(Goal {
        name: "Trip".into(),
        target_cents: 500_000,
        spending_reduces: false,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(a.goals().unwrap()[0].saved_cents, 100_000);
    // Applying again changes nothing; a rule for a goal that doesn't exist is refused.
    assert_eq!(a.apply_smart_rule(saved.rule.id).unwrap(), 0);
    assert!(a
        .save_smart_rule(rule(
            merchant("x"),
            Actions {
                goal: Some("ffffffffffff".into()),
                ..Default::default()
            }
        ))
        .unwrap_err()
        .contains("no longer exists"));
}

#[test]
fn both_sides_of_one_transfer_count_once() {
    use fin_app::goals::Goal;
    let mut a = App::in_memory().unwrap().with_clock(|| d(2026, 11, 16));
    a.import_statement(
        "Date,Description,Amount\n10/02/2026,TO ALLY SAVINGS,-500.00\n".as_bytes(),
        "Checking",
        "checking",
    )
    .unwrap();
    a.import_statement(
        "Date,Description,Amount\n10/03/2026,FROM CHECKING ALLY,500.00\n".as_bytes(),
        "Ally",
        "savings",
    )
    .unwrap();
    a.set_goal(Goal {
        name: "Fund".into(),
        target_cents: 1_000_000,
        ..Default::default()
    })
    .unwrap();
    let id = a.goals().unwrap()[0].id.clone();
    let s = a
        .save_smart_rule(rule(
            merchant("ally"),
            Actions {
                goal: Some(id),
                ..Default::default()
            },
        ))
        .unwrap();
    a.apply_smart_rule(s.rule.id).unwrap();
    let g = &a.goals().unwrap()[0];
    assert_eq!(g.rule_lines, 2);
    assert_eq!(g.saved_cents, 50_000, "one $500 move, not $1,000");
}
