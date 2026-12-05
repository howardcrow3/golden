use fin_app::App;
use fin_core::NaiveDate;

fn app() -> App {
    App::in_memory()
        .unwrap()
        .with_clock(|| NaiveDate::from_ymd_opt(2026, 11, 20).unwrap())
}

fn receipt(shop: &str, date: &str, total: &str) -> String {
    format!(
        "{shop}\n12 Main St\n{date} 4:32 PM\nItem one 1.00\nSUBTOTAL {total}\nTAX 0.00\nTOTAL ${total}\nVISA ****1234\nThank you for shopping"
    )
}

fn statement(a: &mut App) {
    a.import_statement(
        b"Date,Description,Amount\n10/17/2026,TRADER JOES #55,-24.18\n10/19/2026,SHELL OIL 5744,-41.00\n10/20/2026,ACME PAYROLL,2500.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
}

#[test]
fn a_receipt_is_recognised_with_its_total() {
    let a = app();
    let d = a
        .vault_add(
            "tj.txt",
            receipt("TRADER JOE'S #123", "10/17/2026", "24.18").as_bytes(),
        )
        .unwrap();
    assert_eq!(d.kind, "Receipt");
    assert!(d
        .fields
        .iter()
        .any(|f| f.label == "Total" && f.cents == 2_418));
}

#[test]
fn a_receipt_links_to_its_one_matching_charge() {
    let mut a = app();
    statement(&mut a);
    a.vault_add(
        "tj.txt",
        receipt("TRADER JOE'S #123", "10/17/2026", "24.18").as_bytes(),
    )
    .unwrap();
    let r = a.match_receipts().unwrap();
    assert_eq!(r.auto_linked, 1);
    let item = &r.items[0];
    assert_eq!(item.status, "linked");
    assert_eq!(item.linked.as_ref().unwrap().cents, -2_418);
    // Running it again changes nothing.
    let again = a.match_receipts().unwrap();
    assert_eq!(again.auto_linked, 0);
    assert_eq!(again.items[0].status, "linked");
}

#[test]
fn a_receipt_adds_no_expense_of_its_own() {
    let mut a = app();
    statement(&mut a);
    let before = a
        .transactions("2026-10-01", "2026-10-31", false)
        .unwrap()
        .len();
    a.vault_add(
        "tj.txt",
        receipt("Trader Joe's", "10/17/2026", "24.18").as_bytes(),
    )
    .unwrap();
    a.match_receipts().unwrap();
    let after = a
        .transactions("2026-10-01", "2026-10-31", false)
        .unwrap()
        .len();
    assert_eq!(before, after);
}

#[test]
fn a_receipt_before_its_statement_waits_unmatched_then_links() {
    let mut a = app();
    a.vault_add(
        "tj.txt",
        receipt("TRADER JOE'S #123", "10/17/2026", "24.18").as_bytes(),
    )
    .unwrap();
    assert_eq!(a.match_receipts().unwrap().items[0].status, "unmatched");
    statement(&mut a);
    let r = a.match_receipts().unwrap();
    assert_eq!((r.auto_linked, r.items[0].status.as_str()), (1, "linked"));
}

#[test]
fn the_same_receipt_twice_is_flagged_not_linked_twice() {
    let mut a = app();
    statement(&mut a);
    let text = receipt("TRADER JOE'S #123", "10/17/2026", "24.18");
    a.vault_add("one.txt", text.as_bytes()).unwrap();
    a.vault_add("two.txt", text.as_bytes()).unwrap();
    let r = a.match_receipts().unwrap();
    let status: Vec<&str> = r.items.iter().map(|i| i.status.as_str()).collect();
    assert_eq!(status, ["linked", "duplicate"]);
}

#[test]
fn two_possible_charges_are_suggested_not_guessed() {
    let mut a = app();
    a.import_statement(
        b"Date,Description,Amount\n10/17/2026,CORNER CAFE,-9.50\n10/18/2026,CORNER CAFE,-9.50\n",
        "Checking",
        "checking",
    )
    .unwrap();
    a.vault_add(
        "cafe.txt",
        receipt("Corner Cafe", "10/17/2026", "9.50").as_bytes(),
    )
    .unwrap();
    let item = &a.match_receipts().unwrap().items[0];
    assert_eq!(item.status, "suggested");
    assert_eq!(item.candidates.len(), 2);
    // Confirming one links it; unlinking puts it back.
    a.link_receipt(item.document_id, item.candidates[0].id)
        .unwrap();
    assert_eq!(a.match_receipts().unwrap().items[0].status, "linked");
    a.unlink_receipt(item.document_id).unwrap();
    assert_ne!(a.match_receipts().unwrap().items[0].status, "linked");
}

#[test]
fn wrong_amount_or_date_is_not_matched() {
    let mut a = app();
    statement(&mut a);
    a.vault_add(
        "a.txt",
        receipt("Trader Joe's", "10/17/2026", "24.19").as_bytes(),
    )
    .unwrap();
    a.vault_add(
        "b.txt",
        receipt("Trader Joe's", "09/01/2026", "24.18").as_bytes(),
    )
    .unwrap();
    let r = a.match_receipts().unwrap();
    assert!(r.items.iter().all(|i| i.status == "unmatched"));
}

#[test]
fn a_second_receipt_for_a_second_identical_purchase_is_not_a_duplicate() {
    let mut a = app();
    // Two real coffees on the same day, and a receipt for each.
    a.import_statement(
        b"Date,Description,Amount\n10/17/2026,CORNER CAFE,-4.50\n10/17/2026,CORNER CAFE,-4.50\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let morning = receipt("Corner Cafe", "10/17/2026", "4.50");
    let afternoon = morning.replace("4:32 PM", "3:05 PM");
    let one = a.vault_add("am.txt", morning.as_bytes()).unwrap();
    a.vault_add("pm.txt", afternoon.as_bytes()).unwrap();
    let first = a.match_receipts().unwrap();
    let pick = first.items[0].candidates[0].id;
    a.link_receipt(one.id, pick).unwrap();
    let r = a.match_receipts().unwrap();
    let second = &r.items[1];
    // The other charge is still unclaimed, so the second receipt is offered it.
    assert_ne!(second.status, "duplicate");
    let other: Vec<i64> = second.candidates.iter().map(|c| c.id).collect();
    let linked = second.linked.as_ref().map(|t| t.id);
    assert!(
        linked.is_some_and(|id| id != pick) || (other.len() == 1 && other[0] != pick),
        "{second:?}"
    );
}

#[test]
fn a_restaurant_receipt_before_the_tip_suggests_the_tipped_charge() {
    let mut a = app();
    // The receipt prints $40.00; the card was charged $48.00 once the tip went on.
    a.import_statement(
        b"Date,Description,Amount\n10/17/2026,LUIGIS TRATTORIA,-48.00\n10/18/2026,OTHER BISTRO,-48.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let before = a
        .transactions("2026-10-01", "2026-10-31", false)
        .unwrap()
        .len();
    a.vault_add(
        "dinner.txt",
        receipt("Luigis Trattoria", "10/16/2026", "40.00").as_bytes(),
    )
    .unwrap();
    let r = a.match_receipts().unwrap();
    // Offered, not linked on a guess, and only the shop's own charge.
    assert_eq!(r.auto_linked, 0);
    let item = &r.items[0];
    assert_eq!(item.status, "suggested");
    assert_eq!(item.candidates.len(), 1);
    assert_eq!(item.candidates[0].cents, -4_800);
    // Confirming it adds nothing: the dinner is still counted once, at what was paid.
    a.link_receipt(r.items[0].document_id, item.candidates[0].id)
        .unwrap();
    assert_eq!(a.match_receipts().unwrap().items[0].status, "linked");
    let after = a
        .transactions("2026-10-01", "2026-10-31", false)
        .unwrap()
        .len();
    assert_eq!(before, after);
}

#[test]
fn a_charge_far_above_the_receipt_is_not_a_tip() {
    let mut a = app();
    a.import_statement(
        b"Date,Description,Amount\n10/17/2026,LUIGIS TRATTORIA,-90.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    a.vault_add(
        "dinner.txt",
        receipt("Luigis Trattoria", "10/17/2026", "40.00").as_bytes(),
    )
    .unwrap();
    assert_eq!(a.match_receipts().unwrap().items[0].status, "unmatched");
}

#[test]
fn a_second_copy_of_a_tipped_receipt_is_a_duplicate() {
    let mut a = app();
    a.import_statement(
        b"Date,Description,Amount\n10/17/2026,LUIGIS TRATTORIA,-48.00\n",
        "Checking",
        "checking",
    )
    .unwrap();
    let text = receipt("Luigis Trattoria", "10/17/2026", "40.00");
    let one = a.vault_add("dinner.txt", text.as_bytes()).unwrap();
    a.vault_add("dinner (1).txt", format!("{text}\n").as_bytes())
        .unwrap();
    let pick = a.match_receipts().unwrap().items[0].candidates[0].id;
    a.link_receipt(one.id, pick).unwrap();
    let r = a.match_receipts().unwrap();
    assert_eq!(r.items[1].status, "duplicate", "{:?}", r.items[1]);
}

#[test]
fn after_the_trial_matches_are_shown_but_not_saved() {
    let mut a = app();
    a.license_status(NaiveDate::from_ymd_opt(2026, 11, 15).unwrap())
        .unwrap();
    statement(&mut a);
    a.vault_add(
        "tj.txt",
        receipt("TRADER JOE'S #123", "10/17/2026", "24.18").as_bytes(),
    )
    .unwrap();
    let a = a.with_clock(|| NaiveDate::from_ymd_opt(2027, 1, 1).unwrap());
    assert!(
        !a.license_status(NaiveDate::from_ymd_opt(2027, 1, 1).unwrap())
            .unwrap()
            .can_edit
    );
    let r = a.match_receipts().unwrap();
    assert_eq!(r.auto_linked, 0);
    assert_eq!(r.items[0].status, "suggested");
    assert_eq!(r.items[0].candidates[0].cents, -2_418);
    // Nothing was written: it is still only a suggestion next time.
    assert_eq!(a.match_receipts().unwrap().items[0].status, "suggested");
}
