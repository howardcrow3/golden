use fin_app::App;
use fin_core::NaiveDate;

fn app() -> App {
    App::in_memory()
        .unwrap()
        .with_clock(|| NaiveDate::from_ymd_opt(2026, 11, 16).unwrap())
}
const CSV: &[u8] = b"Date,Description,Amount\n09/01/2026,ACME PAYROLL,3000.00\n10/01/2026,ACME PAYROLL,3000.00\n11/01/2026,ACME PAYROLL,3000.00\n09/03/2026,NETFLIX.COM,-15.49\n10/03/2026,NETFLIX.COM,-15.49\n11/03/2026,NETFLIX.COM,-15.49\n";

fn status(a: &App, key: &str) -> String {
    a.onboarding()
        .unwrap()
        .stages
        .into_iter()
        .flat_map(|s| s.sections)
        .find(|s| s.key == key)
        .unwrap()
        .status
}

#[test]
fn a_new_install_starts_at_stage_one_and_needs_an_account() {
    let a = app();
    let o = a.onboarding().unwrap();
    assert_eq!(o.stage, 1);
    assert_eq!(o.stages.len(), 3);
    let s1 = &o.stages[0];
    assert!(!s1.can_finish);
    assert!(s1
        .why_not
        .as_deref()
        .unwrap()
        .contains("at least one account"));
    assert!(s1.sections.iter().all(|s| s.status == "open"));
    // Answering every section still needs an account: import is the foundation.
    for k in ["banks", "investments", "loans"] {
        a.set_onboarding_answer(k, Some("none")).unwrap();
    }
    assert!(a.finish_onboarding_stage(1).is_err());
}

#[test]
fn someone_with_accounts_from_before_stages_keeps_everything_open() {
    let mut a = app();
    a.import_statement(CSV, "Checking", "checking").unwrap();
    assert_eq!(a.onboarding().unwrap().stage, fin_app::onboarding::DONE);
}

#[test]
fn imports_mark_sections_found_and_stages_advance_in_order() {
    let mut a = app();
    assert_eq!(a.onboarding().unwrap().stage, 1);
    a.import_statement(CSV, "Checking", "checking").unwrap();
    // Stage was stored as 1 before the import, so it stays 1 (no jump to done).
    let o = a.onboarding().unwrap();
    assert_eq!(o.stage, 1);
    assert_eq!(status(&a, "banks"), "found");
    assert!(
        !o.stages[0].can_finish,
        "investments and loans are still open"
    );
    a.set_onboarding_answer("investments", Some("later"))
        .unwrap();
    a.set_onboarding_answer("loans", Some("none")).unwrap();
    assert!(
        a.finish_onboarding_stage(2).is_err(),
        "only the current stage"
    );
    let o = a.finish_onboarding_stage(1).unwrap();
    assert_eq!(o.stage, 2);
    assert_eq!(
        o.later.iter().map(|s| s.key).collect::<Vec<_>>(),
        vec!["investments"]
    );
    assert_eq!(status(&a, "pay"), "found");
    assert_eq!(status(&a, "spending"), "found");
    assert_eq!(status(&a, "transfers"), "open");
}

#[test]
fn answers_can_be_taken_back_and_bad_ones_are_refused() {
    let a = app();
    a.set_onboarding_answer("home", Some("later")).unwrap();
    assert_eq!(status(&a, "home"), "later");
    a.set_onboarding_answer("home", None).unwrap();
    assert_eq!(status(&a, "home"), "open");
    assert!(a.set_onboarding_answer("home", Some("maybe")).is_err());
    assert!(a.set_onboarding_answer("nope", Some("none")).is_err());
}

#[test]
fn skipping_opens_everything_and_keeps_answers() {
    let a = app();
    a.set_onboarding_answer("loans", Some("none")).unwrap();
    let o = a.skip_onboarding().unwrap();
    assert_eq!(o.stage, fin_app::onboarding::DONE);
    assert_eq!(status(&a, "loans"), "none");
    // Skipping isn't saying no to setup: it stays in the sidebar with what's left.
    assert!(o.in_sidebar);
}

#[test]
fn done_with_setup_leaves_the_sidebar_and_can_come_back() {
    let a = app();
    let o = a.hide_onboarding(true).unwrap();
    assert_eq!(o.stage, fin_app::onboarding::DONE);
    assert!(!o.in_sidebar);
    assert!(!a.onboarding().unwrap().in_sidebar);
    assert!(a.hide_onboarding(false).unwrap().in_sidebar);
}

#[test]
fn finishing_stage_three_finishes_setup() {
    let mut a = app();
    a.onboarding().unwrap();
    a.import_statement(CSV, "Checking", "checking").unwrap();
    for k in ["investments", "loans"] {
        a.set_onboarding_answer(k, Some("none")).unwrap();
    }
    a.finish_onboarding_stage(1).unwrap();
    for k in ["spending", "transfers"] {
        a.set_onboarding_answer(k, Some("done")).unwrap();
    }
    a.finish_onboarding_stage(2).unwrap();
    for k in ["household", "home"] {
        a.set_onboarding_answer(k, Some("later")).unwrap();
    }
    let o = a.finish_onboarding_stage(3).unwrap();
    assert_eq!(o.stage, fin_app::onboarding::DONE);
    assert_eq!(o.later.len(), 2);
}

#[test]
fn pay_names_are_kept_and_cleared() {
    let a = app();
    let o = a
        .set_onboarding_pay_name("ACME PAYROLL", Some(" Jordan "))
        .unwrap();
    assert_eq!(
        o.pay_names.get("ACME PAYROLL").map(String::as_str),
        Some("Jordan")
    );
    let o = a.set_onboarding_pay_name("ACME PAYROLL", Some("")).unwrap();
    assert!(o.pay_names.is_empty());
}

const STUB: &str = "Employer: Acme Corp
Pay Period Beginning: 10/01/2026
Pay Period Ending: 10/15/2026
Pay Date: 10/20/2026
Gross Pay 4,000.00 80,000.00
Federal Income Tax 420.00
State Income Tax 180.00
Social Security 248.00
Medicare 58.00
401(k) 320.00
Health Insurance 110.00
Net Pay 2,664.00
";

#[test]
fn a_paystub_adds_pay_and_is_kept_in_documents() {
    let mut a = app();
    let o = a.add_paystub("stub.txt", STUB.as_bytes()).unwrap();
    assert_eq!(o.pay_sources.len(), 1);
    let p = &o.pay_sources[0];
    assert_eq!(p.label, "Acme Corp");
    assert_eq!(p.cadence, "semimonthly");
    assert_eq!(
        (p.net_cents, p.gross_cents, p.retirement_cents),
        (266_400, 400_000, 32_000)
    );
    assert!(p.document_id.is_some());
    assert_eq!(a.vault_list("").unwrap().len(), 1);
    // A newer stub from the same employer takes its place; the pay section counts as found.
    let o = a
        .add_paystub(
            "stub2.txt",
            STUB.replace("10/20/2026", "11/05/2026")
                .replace("2,664.00", "2,700.00")
                .replace("110.00", "74.00")
                .as_bytes(),
        )
        .unwrap();
    assert_eq!(o.pay_sources.len(), 1);
    assert_eq!(o.pay_sources[0].net_cents, 270_000);
    assert_eq!(status(&a, "pay"), "found");
    assert!(a.add_paystub("x.txt", b"hello").is_err());
}

#[test]
fn pay_can_be_added_by_hand_changed_and_removed() {
    let a = app();
    let p = fin_app::onboarding::PaySource {
        label: "Consulting".into(),
        cadence: "irregular".into(),
        net_cents: 900_000,
        source: "hand".into(),
        ..Default::default()
    };
    let o = a.save_pay_source(p.clone()).unwrap();
    let mut saved = o.pay_sources[0].clone();
    assert!(!saved.id.is_empty());
    saved.whose = "Howard".into();
    let o = a.save_pay_source(saved.clone()).unwrap();
    assert_eq!(o.pay_sources.len(), 1);
    assert_eq!(o.pay_sources[0].whose, "Howard");
    assert!(a
        .save_pay_source(fin_app::onboarding::PaySource {
            net_cents: 0,
            ..p.clone()
        })
        .is_err());
    assert!(a
        .save_pay_source(fin_app::onboarding::PaySource {
            cadence: "sometimes".into(),
            ..p
        })
        .is_err());
    assert!(a
        .remove_pay_source(&saved.id)
        .unwrap()
        .pay_sources
        .is_empty());
}

#[test]
fn back_from_a_stage_returns_to_the_one_before() {
    let mut a = app();
    assert_eq!(a.onboarding().unwrap().stage, 1);
    a.import_statement(CSV, "Checking", "checking").unwrap();
    for k in ["investments", "loans"] {
        a.set_onboarding_answer(k, Some("later")).unwrap();
    }
    assert_eq!(a.finish_onboarding_stage(1).unwrap().stage, 2);
    assert_eq!(a.back_onboarding_stage(2).unwrap().stage, 1);
    assert!(a.back_onboarding_stage(1).is_err());
    assert_eq!(a.finish_onboarding_stage(1).unwrap().stage, 2);
}
