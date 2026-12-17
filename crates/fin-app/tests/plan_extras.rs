//! Glide path, tax-law what-if and paying planned events from a chosen account, through the app.
use fin_app::household::{EventRow, Household, TaxLawRow};
use fin_app::App;
use fin_core::NaiveDate;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 16).unwrap()
}

fn app() -> App {
    let a = App::in_memory()
        .unwrap()
        .with_clock(today)
        .with_sample_household();
    let mut h = Household::sample();
    h.events.push(EventRow {
        id: String::new(),
        label: "New car".into(),
        year: 2031,
        cents: 4_000_000,
        off: false,
        pay_from: None,
    });
    a.save_household(&h).unwrap();
    a
}

#[test]
fn views_work_before_anything_is_entered() {
    let a = App::in_memory().unwrap().with_clock(today);
    let g = a.glide_path(None).unwrap();
    assert!(g.assumed && g.example);
    let t = a.tax_law(None).unwrap();
    assert!(t.assumed && t.example);
}

#[test]
fn saving_a_glide_path_puts_it_in_the_plan() {
    let a = app();
    let mut g = a.glide_path(None).unwrap().glide;
    g.on = true;
    a.save_glide_path(Some(g.clone())).unwrap();
    let h = a.household().unwrap();
    assert_eq!(h.glide, Some(g));
    let (plan, _) = a.plan(today()).unwrap();
    assert!(plan.extra.glide.is_some());
    let v = a.glide_path(None).unwrap();
    assert!(!v.assumed);
    a.save_glide_path(None).unwrap();
    assert!(a.household().unwrap().glide.is_none());
}

#[test]
fn a_bad_glide_path_is_refused() {
    let a = app();
    let mut g = a.glide_path(None).unwrap().glide;
    g.end_stock_bp = 12_000;
    assert!(a.save_glide_path(Some(g)).is_err());
}

#[test]
fn a_tax_law_change_turned_on_raises_lifetime_taxes() {
    let a = app();
    let row = TaxLawRow::from_preset("higher", true).unwrap();
    a.save_tax_law(Some(row)).unwrap();
    let (plan, _) = a.plan(today()).unwrap();
    assert!(plan.extra.tax_law.is_some());
    let v = a.tax_law(None).unwrap();
    assert!(v.tax_law.on);
    assert!(v.changed_law.lifetime_taxes_cents > v.today_law.lifetime_taxes_cents);
}

#[test]
fn an_event_can_be_paid_from_roth() {
    let a = app();
    let mut h = a.household().unwrap();
    h.events[0].pay_from = Some("roth".into());
    a.save_household(&h).unwrap();
    let (plan, _) = a.plan(today()).unwrap();
    assert_eq!(plan.extra.paid_from.len(), 1);
    assert_eq!(plan.extra.paid_from[0].year, 2031);
    h.events[0].pay_from = Some("piggy bank".into());
    assert!(h.plan_input(today()).is_err());
    h.events[0].pay_from = None;
    assert!(h.plan_input(today()).unwrap().extra.paid_from.is_empty());
}

#[test]
fn a_glide_path_in_an_alternate_plan_leaves_the_base_plan_alone() {
    let a = app();
    let alt = a.new_plan("Glide").unwrap();
    a.set_active_plan(Some(alt.id)).unwrap();
    let mut g = a.glide_path(None).unwrap().glide;
    g.on = true;
    a.save_glide_path(Some(g)).unwrap();
    assert!(a.viewed_household().unwrap().glide.is_some());
    assert!(a.household().unwrap().glide.is_none());
}
