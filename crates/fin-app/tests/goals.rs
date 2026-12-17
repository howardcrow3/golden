use fin_app::goals::Goal;
use fin_app::App;
use fin_core::NaiveDate;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 16).unwrap()
}

fn goal(name: &str, target: i64, saved: i64, by: &str) -> Goal {
    Goal {
        id: String::new(),
        name: name.into(),
        target_cents: target,
        saved_cents: saved,
        by_date: by.into(),
        ..Default::default()
    }
}

fn empty() -> App {
    App::in_memory().unwrap().with_clock(today)
}

/// Three completed months (Aug-Oct) that each keep $2,000.
fn with_history() -> App {
    let mut app = empty();
    let mut s = String::from("Date,Description,Amount\n");
    for m in [8, 9, 10] {
        s += &format!(
            "{m:02}/01/2026,ACME PAYROLL,5000.00\n{m:02}/03/2026,RENT PAYMENT LANDLORD,-3000.00\n"
        );
    }
    app.import_statement(s.as_bytes(), "Checking", "checking")
        .unwrap();
    app
}

#[test]
fn monthly_need_rounds_up_and_counts_part_months() {
    let a = empty();
    // Nov 16 to Dec 16 is one month; to Feb 20 it is 4 (Dec, Jan, Feb, and a bit).
    a.set_goal(goal("Trip", 100_000, 0, "2027-02-20")).unwrap();
    let g = &a.goals().unwrap()[0];
    assert_eq!(g.months_left, 4);
    assert_eq!(g.monthly_needed_cents, 25_000);
    a.set_goal(goal("Odd", 100_001, 0, "2027-02-20")).unwrap();
    let odd = a
        .goals()
        .unwrap()
        .into_iter()
        .find(|g| g.name == "Odd")
        .unwrap();
    assert_eq!(odd.monthly_needed_cents, 25_001);
}

#[test]
fn what_is_already_saved_counts() {
    let a = empty();
    a.set_goal(goal("Car", 1_000_000, 400_000, "2027-11-16"))
        .unwrap();
    let g = &a.goals().unwrap()[0];
    assert_eq!(g.percent, 40);
    assert_eq!(g.monthly_needed_cents, 50_000);
}

#[test]
fn status_compares_with_what_is_actually_kept() {
    let a = with_history();
    a.set_goal(goal("Easy", 600_000, 0, "2027-11-16")).unwrap(); // $500 a month
    a.set_goal(goal("Hard", 6_000_000, 0, "2027-11-16"))
        .unwrap(); // $5,000 a month
    let rows = a.goals().unwrap();
    let easy = rows.iter().find(|g| g.name == "Easy").unwrap();
    let hard = rows.iter().find(|g| g.name == "Hard").unwrap();
    // $2,000 a month finishes $6,000 in 3 months, 9 months before the date.
    assert_eq!(easy.status, "ahead");
    assert_eq!(easy.months_ahead, Some(9));
    assert_eq!(easy.pace_from.as_deref(), Some("typical"));
    assert_eq!(easy.projected.as_deref(), Some("2027-02"));
    assert_eq!(hard.status, "behind");
    assert_eq!(easy.typical_monthly_cents, Some(200_000));
}

#[test]
fn without_history_the_status_is_unknown_not_a_guess() {
    let a = empty();
    a.set_goal(goal("Later", 600_000, 0, "2027-11-16")).unwrap();
    assert_eq!(a.goals().unwrap()[0].status, "unknown");
    assert_eq!(a.goals().unwrap()[0].typical_monthly_cents, None);
}

#[test]
fn done_and_past_due() {
    let a = empty();
    a.set_goal(goal("Done", 100_000, 100_000, "2027-01-01"))
        .unwrap();
    a.set_goal(goal("Over saved", 100_000, 250_000, "2027-01-01"))
        .unwrap();
    a.set_goal(goal("Late", 100_000, 10_000, "2026-10-01"))
        .unwrap();
    let rows = a.goals().unwrap();
    assert_eq!(
        rows.iter().find(|g| g.name == "Done").unwrap().status,
        "done"
    );
    let over = rows.iter().find(|g| g.name == "Over saved").unwrap();
    assert_eq!((over.status.as_str(), over.percent), ("done", 100));
    let late = rows.iter().find(|g| g.name == "Late").unwrap();
    assert_eq!(
        (
            late.status.as_str(),
            late.months_left,
            late.monthly_needed_cents
        ),
        ("past_due", 0, 90_000)
    );
}

#[test]
fn soonest_first_and_same_name_replaces() {
    let a = empty();
    a.set_goal(goal("B later", 1, 0, "2028-01-01")).unwrap();
    a.set_goal(goal("A sooner", 1, 0, "2027-01-01")).unwrap();
    assert_eq!(a.goals().unwrap()[0].name, "A sooner");
    a.set_goal(goal("a SOONER", 5, 0, "2027-01-01")).unwrap();
    let rows = a.goals().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].target_cents, 5);
}

#[test]
fn removing_works_and_unknown_is_an_error() {
    let a = empty();
    a.set_goal(goal("Trip", 100, 0, "2027-01-01")).unwrap();
    a.remove_goal("trip").unwrap();
    assert!(a.goals().unwrap().is_empty());
    assert!(a.remove_goal("trip").is_err());
}

#[test]
fn bad_input_is_refused_with_a_reason() {
    let a = empty();
    assert!(a
        .set_goal(goal("  ", 100, 0, "2027-01-01"))
        .unwrap_err()
        .contains("name"));
    assert!(a
        .set_goal(goal("x", 0, 0, "2027-01-01"))
        .unwrap_err()
        .contains("target"));
    assert!(a
        .set_goal(goal("x", 100, -1, "2027-01-01"))
        .unwrap_err()
        .contains("saved"));
    assert!(a
        .set_goal(goal("x", 100, 0, "next year"))
        .unwrap_err()
        .contains("YYYY-MM-DD"));
}

#[test]
fn editing_is_locked_after_the_trial_but_reading_works() {
    let a = empty();
    a.set_goal(goal("Trip", 100, 0, "2027-01-01")).unwrap();
    a.db().set_setting("first_run", "2026-01-01").unwrap();
    assert!(a.set_goal(goal("New", 100, 0, "2027-01-01")).is_err());
    assert!(a.remove_goal("Trip").is_err());
    assert_eq!(a.goals().unwrap().len(), 1);
}

#[test]
fn goals_and_debt_terms_travel_in_a_backup() {
    let mut src = App::in_memory().unwrap().with_clock(today);
    src.import_statement(
        "Date,Description,Amount\n10/01/2026,STORE,-100.00\n".as_bytes(),
        "Visa",
        "credit",
    )
    .unwrap();
    src.set_goal(goal("Trip", 100_000, 0, "2027-06-01"))
        .unwrap();
    src.set_debt_terms("Visa", 1999, 2_500).unwrap();
    let json = src.backup_json().unwrap();
    let mut fresh = App::in_memory().unwrap().with_clock(today);
    fresh.restore_backup(&json).unwrap();
    assert_eq!(fresh.goals().unwrap()[0].name, "Trip");
    assert!(fresh.debt_plan(0).unwrap().debts[0].has_terms);
}

#[test]
fn linked_accounts_fill_goals_and_each_dollar_counts_once() {
    use fin_app::goals::GoalLink;
    let mut app = empty();
    app.import_statement(
        "Date,Description,Amount\n11/01/2026,DEPOSIT,6000.00\n".as_bytes(),
        "Savings",
        "savings",
    )
    .unwrap();
    let savings = app
        .accounts()
        .unwrap()
        .into_iter()
        .find(|a| a.name == "Savings")
        .unwrap()
        .id;
    // A set $1,000 for the car, then the whole of what's left for the trip.
    app.set_goal(Goal {
        id: String::new(),
        links: vec![GoalLink {
            account_id: savings,
            cents: Some(100_000),
        }],
        ..goal("Car", 500_000, 0, "2027-11-01")
    })
    .unwrap();
    app.set_goal(Goal {
        id: String::new(),
        links: vec![GoalLink {
            account_id: savings,
            cents: None,
        }],
        ..goal("Trip", 1_000_000, 123, "2027-11-01")
    })
    .unwrap();
    // A second whole-balance goal on the same account gets nothing left over.
    app.set_goal(Goal {
        id: String::new(),
        links: vec![GoalLink {
            account_id: savings,
            cents: None,
        }],
        ..goal("Roof", 300_000, 0, "2027-11-01")
    })
    .unwrap();
    let rows = app.goals().unwrap();
    let saved = |n: &str| rows.iter().find(|r| r.name == n).unwrap().saved_cents;
    assert_eq!(saved("Car"), 100_000);
    assert_eq!(saved("Trip"), 500_000, "what's left, not the typed $1.23");
    assert_eq!(saved("Roof"), 0);
    assert_eq!(
        rows.iter()
            .find(|r| r.name == "Trip")
            .unwrap()
            .linked_accounts,
        ["Savings"]
    );
    assert!(app
        .set_goal(Goal {
            id: String::new(),
            links: vec![GoalLink {
                account_id: 9999,
                cents: None
            }],
            ..goal("Bad", 100, 0, "2027-11-01")
        })
        .is_err());
}

#[test]
fn a_planned_monthly_amount_sets_the_pace() {
    let a = with_history();
    // $1,200 over 12 months is $100 a month; planning exactly that is on track.
    a.set_goal(Goal {
        monthly_cents: Some(10_000),
        ..goal("Exact", 120_000, 0, "2027-11-16")
    })
    .unwrap();
    a.set_goal(Goal {
        monthly_cents: Some(5_000),
        ..goal("Slow", 120_000, 0, "2027-11-16")
    })
    .unwrap();
    let rows = a.goals().unwrap();
    let exact = rows.iter().find(|g| g.name == "Exact").unwrap();
    let slow = rows.iter().find(|g| g.name == "Slow").unwrap();
    assert_eq!(exact.status, "on_track");
    assert_eq!(exact.pace_from.as_deref(), Some("planned"));
    assert_eq!(slow.status, "behind");
    assert_eq!(slow.months_ahead, Some(-12));
}

#[test]
fn a_goal_can_have_no_date_and_can_be_overshot() {
    let a = with_history();
    a.set_goal(goal("Someday", 1_000_000, 0, "")).unwrap();
    a.set_goal(goal("Over", 100_000, 210_000, "2027-01-01"))
        .unwrap();
    let rows = a.goals().unwrap();
    // Dated goals first.
    assert_eq!(rows[0].name, "Over");
    assert_eq!(rows[0].percent, 100);
    assert_eq!(rows[0].percent_raw, 210);
    assert_eq!(rows[0].status, "done");
    let some = &rows[1];
    assert_eq!(some.status, "no_date");
    assert_eq!(some.months_left, 0);
    assert_eq!(
        some.projected.as_deref(),
        Some("2027-04"),
        "$10,000 at $2,000 a month"
    );
    assert_eq!(some.kind, "save");
}

#[test]
fn pay_down_goals_measure_what_a_debt_has_dropped_by() {
    use fin_app::add_accounts::NewDebt;
    use fin_app::goals::GoalLink;
    let a = empty();
    let card = a
        .add_debt(&NewDebt {
            name: "Visa".into(),
            kind: "Credit card".into(),
            owed_cents: 400_000,
            apr_bp: 2_199,
            payment_cents: 10_000,
            term_months: None,
        })
        .unwrap();
    // Started when the card owed $6,000: $2,000 is paid off.
    a.set_goal(Goal {
        kind: "pay_down".into(),
        links: vec![GoalLink {
            account_id: card,
            cents: None,
        }],
        start_cents: Some(600_000),
        target_cents: 0,
        ..goal("Clear the Visa", 0, 0, "2027-11-16")
    })
    .unwrap();
    let g = &a.goals().unwrap()[0];
    assert_eq!(g.kind, "pay_down");
    assert_eq!(
        g.target_cents, 600_000,
        "the whole debt when no target is given"
    );
    assert_eq!(g.saved_cents, 200_000);
    assert_eq!(g.owed_cents, Some(400_000));
    assert_eq!(g.percent, 33);
    assert_eq!(g.linked_accounts, ["Visa"]);
    // The debt's minimum sets the pace once it is known.
    a.set_debt_terms("Visa", 2_199, 20_000).unwrap();
    let g = &a.goals().unwrap()[0];
    assert_eq!(g.pace_from.as_deref(), Some("minimum"));
    assert_eq!(
        g.projected.as_deref(),
        Some("2028-07"),
        "$4,000 at $200 is 20 months"
    );
    // Editing it later keeps where it started.
    a.set_goal(Goal {
        kind: "pay_down".into(),
        links: vec![GoalLink {
            account_id: card,
            cents: None,
        }],
        target_cents: 600_000,
        ..goal("Clear the Visa", 0, 0, "")
    })
    .unwrap();
    assert_eq!(a.goals().unwrap()[0].start_cents, Some(600_000));
    // A new pay-down goal starts from what is owed now; it needs a debt.
    a.set_goal(Goal {
        kind: "pay_down".into(),
        links: vec![GoalLink {
            account_id: card,
            cents: None,
        }],
        ..goal("Visa again", 0, 0, "")
    })
    .unwrap();
    let again = a
        .goals()
        .unwrap()
        .into_iter()
        .find(|g| g.name == "Visa again")
        .unwrap();
    assert_eq!((again.saved_cents, again.target_cents), (0, 400_000));
    assert!(a
        .set_goal(Goal {
            kind: "pay_down".into(),
            ..goal("No debt", 0, 0, "")
        })
        .unwrap_err()
        .contains("card or loan"));
}

#[test]
fn spending_can_be_kept_from_lowering_a_goal() {
    use fin_app::goals::GoalLink;
    let mut a = empty();
    a.import_statement(
        "Date,Description,Amount\n11/05/2026,DEPOSIT,1000.00\n11/10/2026,ATM,-300.00\n".as_bytes(),
        "Savings",
        "savings",
    )
    .unwrap();
    let savings = a.accounts().unwrap()[0].id;
    let link = vec![GoalLink {
        account_id: savings,
        cents: None,
    }];
    a.set_goal(Goal {
        links: link.clone(),
        started: "2026-11-01".into(),
        ..goal("Fund", 500_000, 0, "")
    })
    .unwrap();
    assert_eq!(a.goals().unwrap()[0].saved_cents, 70_000);
    a.set_goal(Goal {
        links: link,
        started: "2026-11-01".into(),
        spending_reduces: false,
        ..goal("Fund", 500_000, 0, "")
    })
    .unwrap();
    let g = &a.goals().unwrap()[0];
    assert_eq!(g.saved_cents, 100_000, "the $300 taken out still counts");
    assert!(!g.spending_reduces);
}

#[test]
fn pictures_are_names_or_small_images() {
    let a = empty();
    a.set_goal(Goal {
        image: "trip".into(),
        ..goal("Trip", 100, 0, "")
    })
    .unwrap();
    assert_eq!(a.goals().unwrap()[0].image, "trip");
    assert!(a
        .set_goal(Goal {
            image: "javascript:alert(1)".into(),
            ..goal("Bad", 100, 0, "")
        })
        .is_err());
    assert!(a
        .set_goal(Goal {
            image: format!("data:image/png;base64,{}", "A".repeat(400_000)),
            ..goal("Big", 100, 0, "")
        })
        .unwrap_err()
        .contains("too large"));
}
