//! A 1099-B's gains reach the tax estimate.
use fin_app::App;

const FORM: &str = "Form 1099-B 2025 Proceeds From Broker and Barter Exchange Transactions
Short-term transactions for which basis is reported to the IRS 12,000.00 10,500.00 0.00 250.00 1,750.00 0.00
Long-term transactions for which basis is reported to the IRS 30,000.00 18,000.00 0.00 0.00 12,000.00 0.00
";

#[test]
fn a_1099b_in_the_vault_gives_the_years_gains() {
    let a = App::in_memory().unwrap();
    let d = a.vault_add("1099-B 2025.txt", FORM.as_bytes()).unwrap();
    assert_eq!(d.kind, "1099-B", "{d:?}");
    let g = a.gains_from_documents(2025).unwrap();
    assert_eq!(g.short_term_cents, 175_000);
    assert_eq!(g.long_term_cents, 1_200_000);
    assert_eq!(g.forms.len(), 1);
    assert!(a.gains_from_documents(2024).unwrap().forms.is_empty());
}
