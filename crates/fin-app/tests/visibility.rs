use fin_app::App;

fn app() -> App {
    let mut a = App::in_memory().unwrap();
    a.import_statement(
        b"Date,Description,Amount\n11/02/2026,SHELL,-12.50\n11/03/2026,GIFT SHOP,-40.00\n",
        "Joint",
        "checking",
    )
    .unwrap();
    a
}

#[test]
fn accounts_start_shared_and_can_be_balance_only_or_private() {
    let a = app();
    let id = a.accounts().unwrap()[0].id;
    assert_eq!(a.accounts().unwrap()[0].visibility, "shared");
    a.set_account_visibility(id, "Balance only").unwrap();
    assert_eq!(a.accounts().unwrap()[0].visibility, "balance");
    a.set_account_visibility(id, "private").unwrap();
    assert_eq!(a.accounts().unwrap()[0].visibility, "private");
    assert!(a.set_account_visibility(id, "secret").is_err());
    assert!(a.set_account_visibility(999, "shared").is_err());
}

#[test]
fn a_private_line_still_counts_in_every_total() {
    let a = app();
    let before = a.accounts().unwrap()[0].balance_cents;
    let gift = a
        .transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .into_iter()
        .find(|t| t.payee.contains("GIFT"))
        .unwrap();
    a.set_txn_private(gift.id, true).unwrap();
    let rows = a.transactions("2026-01-01", "2026-12-31", false).unwrap();
    assert!(rows.iter().find(|t| t.id == gift.id).unwrap().private);
    assert_eq!(rows.iter().filter(|t| t.private).count(), 1);
    assert_eq!(a.accounts().unwrap()[0].balance_cents, before);
    a.set_txn_private(gift.id, false).unwrap();
    assert!(a.set_txn_private(424242, true).is_err());
}
