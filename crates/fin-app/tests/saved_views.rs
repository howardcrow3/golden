use fin_app::saved_views::SavedView;
use fin_app::App;

fn view(name: &str, days: Option<u32>) -> SavedView {
    SavedView {
        name: name.into(),
        query: " coffee -starbucks ".into(),
        only_uncategorized: false,
        side: "all".into(),
        days,
        from: None,
        to: None,
    }
}

#[test]
fn views_are_saved_replaced_by_name_and_deleted() {
    let a = App::in_memory().unwrap();
    assert!(a.save_view(view("  ", Some(30))).is_err());
    assert!(
        a.save_view(view("Coffee", None)).is_err(),
        "needs days or dates"
    );
    let v = a.save_view(view("Coffee", Some(30))).unwrap();
    assert_eq!(v[0].query, "coffee -starbucks");
    a.save_view(view("coffee", Some(90))).unwrap();
    let v = a.saved_views().unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].days, Some(90));
    let fixed = SavedView {
        from: Some("2026-01-01".into()),
        to: Some("2026-03-31".into()),
        ..view("Q1", None)
    };
    a.save_view(fixed).unwrap();
    assert_eq!(a.saved_views().unwrap().len(), 2);
    assert_eq!(a.delete_view("COFFEE").unwrap().len(), 1);
}
