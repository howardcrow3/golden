use fin_app::stock_options::{StoredGrant, PLAN_LABEL};
use fin_app::App;
use fin_core::NaiveDate;
use fin_plan::options::{OptionGrant, OptionKind};

fn app() -> App {
    App::in_memory()
        .unwrap()
        .with_clock(|| NaiveDate::from_ymd_opt(2026, 6, 1).unwrap())
}

fn grant(kind: OptionKind) -> StoredGrant {
    StoredGrant {
        grant: OptionGrant {
            name: "Acme".into(),
            kind,
            shares: 4_800,
            strike_cents: 200,
            grant_date: "2025-03-15".into(),
            cliff_months: 12,
            vest_months: 48,
            exercised: 0,
        },
        price_cents: 1_200,
    }
}

#[test]
fn a_grant_shows_what_has_vested_and_what_comes_next() {
    let a = app();
    let s = a.save_option_grant(None, grant(OptionKind::Nso)).unwrap();
    let g = &s.grants[0];
    // Cliff in March (1,200) plus April and May (2 × 100).
    assert_eq!(g.vested, 1_400);
    assert_eq!(g.unvested, 3_400);
    assert_eq!(g.exercisable_spread_cents, 1_400 * 1_000);
    assert_eq!(g.next_vest.as_deref(), Some("2026-06-15"));
    assert_eq!(g.next_vest_shares, 100);
    // 2026 counts only June to December: 7 × 100.
    assert_eq!(g.years[0].year, 2026);
    assert_eq!(g.years[0].shares, 700);
    assert_eq!(g.years.iter().map(|y| y.shares).sum::<i64>(), 3_400);
    // NSO only: no AMT hint.
    assert!(s.amt.is_none());
}

#[test]
fn iso_grants_get_an_amt_hint() {
    let a = app();
    let s = a.save_option_grant(None, grant(OptionKind::Iso)).unwrap();
    let amt = s.amt.unwrap();
    assert_eq!(amt.iso_spread_cents, 1_400_000);
    assert!(amt.free_spread_cents > 0);
    // $14,000 of spread fits inside the room at the sample household's wages.
    assert_eq!(amt.amt_if_all_cents, 0, "{amt:?}");
}

#[test]
fn vests_go_into_the_plan_once_and_are_replaced_when_added_again() {
    let a = app();
    a.save_option_grant(None, grant(OptionKind::Nso)).unwrap();
    let years = a.add_options_to_plan().unwrap();
    assert_eq!(years, 4); // 2026 to 2029
    let h = a.household().unwrap();
    let added: Vec<_> = h
        .streams
        .iter()
        .filter(|s| s.label.starts_with(PLAN_LABEL))
        .collect();
    assert_eq!(added.len(), 4);
    assert_eq!(added[0].start_year, Some(2026));
    assert_eq!(added[0].end_year, Some(2026));
    assert_eq!(added[0].annual_cents, 700 * 1_000);
    assert_eq!(added[0].kind, None);
    // Again: replaced, not doubled.
    a.add_options_to_plan().unwrap();
    let h = a.household().unwrap();
    assert_eq!(
        h.streams
            .iter()
            .filter(|s| s.label.starts_with(PLAN_LABEL))
            .count(),
        4
    );
    // ISO sold at vest is ordinary income without payroll tax.
    a.save_option_grant(Some(0), grant(OptionKind::Iso))
        .unwrap();
    a.add_options_to_plan().unwrap();
    let h = a.household().unwrap();
    assert!(h
        .streams
        .iter()
        .filter(|s| s.label.starts_with(PLAN_LABEL))
        .all(|s| s.kind.as_deref() == Some("other")));
    // And the plan still runs.
    assert!(a.plan(NaiveDate::from_ymd_opt(2026, 6, 1).unwrap()).is_ok());
}

#[test]
fn grants_can_be_changed_and_removed() {
    let a = app();
    a.save_option_grant(None, grant(OptionKind::Nso)).unwrap();
    let mut g = grant(OptionKind::Nso);
    g.grant.exercised = 1_000;
    let s = a.save_option_grant(Some(0), g).unwrap();
    assert_eq!(s.grants[0].exercisable, 400);
    assert!(a
        .save_option_grant(Some(5), grant(OptionKind::Nso))
        .is_err());
    let mut bad = grant(OptionKind::Nso);
    bad.price_cents = -1;
    assert!(a.save_option_grant(None, bad).is_err());
    assert!(a.delete_option_grant(0).unwrap().grants.is_empty());
}
