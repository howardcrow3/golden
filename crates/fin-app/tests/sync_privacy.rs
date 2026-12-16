//! What a partner's copy receives for Shared, Balance only and Private accounts and lines.
use fin_app::App;

const CSV: &[u8] =
    b"Date,Description,Amount\n11/02/2026,SHELL,-12.50\n11/03/2026,GIFT SHOP,-40.00\n";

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

fn payees(a: &App) -> Vec<String> {
    let mut v: Vec<_> = a
        .transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .into_iter()
        .map(|t| t.payee)
        .collect();
    v.sort();
    v
}

fn setup() -> (App, App, u64) {
    let (mut a, mut b, mut t) = (partner(), partner(), 1_000);
    a.import_statement(CSV, "Joint", "checking").unwrap();
    a.import_statement(
        b"Date,Description,Amount\n11/05/2026,BOOKSTORE,-20.00\n",
        "Mine",
        "credit",
    )
    .unwrap();
    sync(&mut a, &mut b, &mut t);
    (a, b, t)
}

fn account(a: &App, name: &str) -> i64 {
    a.accounts()
        .unwrap()
        .into_iter()
        .find(|x| x.name == name)
        .unwrap()
        .id
}

#[test]
fn a_private_account_is_never_sent() {
    let mut a = partner();
    let mut b = partner();
    a.import_statement(CSV, "Joint", "checking").unwrap();
    let id = account(&a, "Joint");
    a.set_account_visibility(id, "private").unwrap();
    let (out, _) = a.sync_round(&[], 1_000).unwrap();
    assert!(out.is_empty(), "{out:?}");
    let mut t = 2_000;
    sync(&mut a, &mut b, &mut t);
    assert!(b.accounts().unwrap().is_empty());
}

#[test]
fn making_an_account_private_takes_it_back_and_sharing_it_again_sends_it_again() {
    let (mut a, mut b, mut t) = setup();
    assert_eq!(b.accounts().unwrap().len(), 2);
    let mine = account(&a, "Mine");
    a.set_account_visibility(mine, "private").unwrap();
    sync(&mut a, &mut b, &mut t);
    assert_eq!(b.accounts().unwrap().len(), 1);
    assert!(!payees(&b).contains(&"BOOKSTORE".to_string()));
    // Still all here.
    assert!(payees(&a).contains(&"BOOKSTORE".to_string()));
    a.set_account_visibility(mine, "shared").unwrap();
    sync(&mut a, &mut b, &mut t);
    assert_eq!(payees(&a), payees(&b));
}

#[test]
fn a_balance_only_account_sends_its_balance_and_no_lines() {
    let (mut a, mut b, mut t) = setup();
    let mine = account(&a, "Mine");
    a.set_account_visibility(mine, "Balance only").unwrap();
    sync(&mut a, &mut b, &mut t);
    let bm = b
        .accounts()
        .unwrap()
        .into_iter()
        .find(|x| x.name == "Mine")
        .unwrap();
    assert_eq!(bm.balance_cents, -2_000);
    assert!(!payees(&b).contains(&"BOOKSTORE".to_string()));
    // A new purchase moves the balance on the partner's copy, without the line.
    a.import_statement(
        b"Date,Description,Amount\n11/06/2026,TOYS,-5.00\n",
        "Mine",
        "credit",
    )
    .unwrap();
    sync(&mut a, &mut b, &mut t);
    let bm = b
        .accounts()
        .unwrap()
        .into_iter()
        .find(|x| x.name == "Mine")
        .unwrap();
    assert_eq!(bm.balance_cents, -2_500);
    assert!(!payees(&b).contains(&"TOYS".to_string()));
    // Shared again: every line arrives and the balance is the real one.
    a.set_account_visibility(mine, "shared").unwrap();
    sync(&mut a, &mut b, &mut t);
    assert_eq!(payees(&a), payees(&b));
    let bm = b
        .accounts()
        .unwrap()
        .into_iter()
        .find(|x| x.name == "Mine")
        .unwrap();
    assert_eq!(bm.balance_cents, -2_500);
}

#[test]
fn a_private_line_sends_its_amount_but_not_what_it_was() {
    let (mut a, mut b, mut t) = setup();
    let gift = a
        .transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .into_iter()
        .find(|x| x.payee.contains("GIFT"))
        .unwrap();
    a.set_note_tags(gift.id, "for Bo", "surprise").unwrap();
    a.set_txn_private(gift.id, true).unwrap();
    sync(&mut a, &mut b, &mut t);
    let rows = b.transactions("2026-01-01", "2026-12-31", false).unwrap();
    assert!(rows
        .iter()
        .all(|r| !r.payee.contains("GIFT") && r.note != "for Bo"));
    let hidden = rows.iter().find(|r| r.amount_cents == -4_000).unwrap();
    assert_eq!(hidden.payee, fin_app::sync_privacy::PRIVATE_PAYEE);
    assert_eq!(
        a.accounts()
            .unwrap()
            .iter()
            .map(|x| x.balance_cents)
            .sum::<i64>(),
        b.accounts()
            .unwrap()
            .iter()
            .map(|x| x.balance_cents)
            .sum::<i64>()
    );
    // The partner renaming the hidden line doesn't change the real one.
    let mut b2 = b;
    b2.set_note_tags(hidden.id, "?", "").unwrap();
    sync(&mut a, &mut b2, &mut t);
    let real = a
        .transactions("2026-01-01", "2026-12-31", false)
        .unwrap()
        .into_iter()
        .find(|x| x.id == gift.id)
        .unwrap();
    assert_eq!(real.note, "for Bo");
    assert!(real.payee.contains("GIFT"));
}

#[test]
fn a_partners_account_is_theirs_to_set() {
    let (_, b, _) = setup();
    let joint = account(&b, "Joint");
    let err = b.set_account_visibility(joint, "private").unwrap_err();
    assert!(err.contains("partner"));
}
