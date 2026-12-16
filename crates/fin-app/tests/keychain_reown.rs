use fin_app::keystore::*;

fn store(pairs: &[(&str, &str)]) -> MemorySecrets {
    let s = MemorySecrets::default();
    for (k, v) in pairs {
        s.items.borrow_mut().insert(k.to_string(), v.to_string());
    }
    s
}

#[test]
fn reown_keeps_the_value_and_leaves_no_spare() {
    let s = store(&[("database-key", "abc")]);
    reown(&s, "database-key", "abc").unwrap();
    assert_eq!(s.get("database-key").unwrap().as_deref(), Some("abc"));
    assert_eq!(s.items.borrow().len(), 1);
}

#[test]
fn reown_that_cannot_save_the_spare_leaves_the_item_alone() {
    let s = store(&[("database-key", "abc")]);
    *s.fail_set_for.borrow_mut() = Some(spare_name("database-key"));
    assert!(reown(&s, "database-key", "abc").is_err());
    assert_eq!(s.get("database-key").unwrap().as_deref(), Some("abc"));
}

#[test]
fn reown_failing_after_the_delete_is_recovered_from_the_spare() {
    let s = store(&[("database-key", "abc")]);
    *s.fail_set_for.borrow_mut() = Some("database-key".into());
    assert!(reown(&s, "database-key", "abc").is_err());
    assert_eq!(s.get("database-key").unwrap(), None);
    *s.fail_set_for.borrow_mut() = None;
    assert_eq!(
        read_recovering(&s, "database-key").unwrap().as_deref(),
        Some("abc")
    );
    assert_eq!(s.get("database-key").unwrap().as_deref(), Some("abc"));
    assert_eq!(s.get(&spare_name("database-key")).unwrap(), None);
}

#[test]
fn read_recovering_is_none_when_nothing_is_saved() {
    let s = MemorySecrets::default();
    assert_eq!(read_recovering(&s, "database-key").unwrap(), None);
}

#[test]
fn read_recovering_prefers_the_real_item() {
    let s = store(&[("k", "real"), ("k.resaving", "spare")]);
    assert_eq!(read_recovering(&s, "k").unwrap().as_deref(), Some("real"));
}

#[test]
fn reown_log_remembers_items_per_version() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("keychain-resaved");
    let log = ReownLog::new(&path, "0.3.3");
    assert!(!log.done("app.golden.desktop/database-key"));
    log.mark("app.golden.desktop/database-key").unwrap();
    log.mark("app.golden.desktop/database-key").unwrap();
    log.mark("studio.turtlebox.golden/feedback-install-key")
        .unwrap();
    assert!(log.done("app.golden.desktop/database-key"));
    assert!(log.done("studio.turtlebox.golden/feedback-install-key"));
    // A new version re-saves again.
    let next = ReownLog::new(&path, "0.3.4");
    assert!(!next.done("app.golden.desktop/database-key"));
    next.mark("app.golden.desktop/database-key").unwrap();
    assert!(!ReownLog::new(&path, "0.3.3").done("studio.turtlebox.golden/feedback-install-key"));
}
