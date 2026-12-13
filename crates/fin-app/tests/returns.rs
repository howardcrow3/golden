use fin_app::returns::{dietz, PortfolioYear};
use fin_app::App;

fn y(year: i32, start: Option<i64>, end: i64, added: i64) -> PortfolioYear {
    PortfolioYear {
        year,
        start_cents: start,
        end_cents: end,
        added_cents: added,
    }
}

#[test]
fn dietz_does_not_count_deposits_as_growth() {
    // 100k start, 10k added, 121k end: 11k gain on 105k = 10.48%.
    let r = dietz(10_000_000, 12_100_000, 1_000_000).unwrap();
    assert!((r - 0.104_761_9).abs() < 1e-6, "{r}");
    assert_eq!(dietz(0, 0, 0), None);
    // Pure deposit, no growth: 0%.
    assert_eq!(dietz(0, 500_000, 500_000), Some(0.0));
}

#[test]
fn years_carry_over_and_sit_beside_the_sp500() {
    let a = App::in_memory().unwrap();
    a.set_portfolio_year(y(2023, Some(10_000_000), 12_000_000, 0))
        .unwrap();
    a.set_portfolio_year(y(2024, None, 13_200_000, 0)).unwrap();
    let r = a.yearly_returns().unwrap();
    assert_eq!(r.years.len(), 2);
    assert_eq!(r.years[1].start_cents, 12_000_000);
    assert!((r.years[0].return_rate.unwrap() - 0.20).abs() < 1e-9);
    assert!((r.years[1].return_rate.unwrap() - 0.10).abs() < 1e-9);
    // The bundled data has 2023 at about 26%.
    assert!((r.years[0].sp500_rate.unwrap() - 0.2606).abs() < 0.001);
    // 1.2 × 1.1 − 1 = 32%.
    assert!((r.yours_total.unwrap() - 0.32).abs() < 1e-9);
    assert!(r.sp500_total.unwrap() > 0.5);
    assert!(r.data_through >= 2025);
}

#[test]
fn a_gap_year_needs_its_own_start() {
    let a = App::in_memory().unwrap();
    a.set_portfolio_year(y(2020, Some(100_000), 110_000, 0))
        .unwrap();
    a.set_portfolio_year(y(2022, None, 120_000, 0)).unwrap();
    let r = a.yearly_returns().unwrap();
    assert_eq!(r.years[1].return_rate, None);
    // Replacing the year with a start fixes it; removing drops it.
    a.set_portfolio_year(y(2022, Some(110_000), 99_000, 0))
        .unwrap();
    assert!((a.yearly_returns().unwrap().years[1].return_rate.unwrap() + 0.10).abs() < 1e-9);
    let r = a.remove_portfolio_year(2020).unwrap();
    assert_eq!(r.years.len(), 1);
}

#[test]
fn bad_years_are_refused() {
    let a = App::in_memory().unwrap();
    assert!(a.set_portfolio_year(y(1800, Some(1), 1, 0)).is_err());
    assert!(a.set_portfolio_year(y(2999, Some(1), 1, 0)).is_err());
    assert!(a.set_portfolio_year(y(2024, Some(1), -5, 0)).is_err());
}

#[test]
fn money_added_comes_from_transfers_into_investment_accounts() {
    let mut a = App::in_memory().unwrap();
    a.import_statement(
        "Date,Description,Amount\n03/01/2025,TRANSFER TO BROKERAGE,-500.00\n".as_bytes(),
        "Checking",
        "checking",
    )
    .unwrap();
    a.import_statement(
        "Date,Description,Amount\n03/02/2025,TRANSFER FROM CHECKING,500.00\n06/30/2025,DIVIDEND,12.34\n"
            .as_bytes(),
        "Brokerage",
        "investment",
    )
    .unwrap();
    // The transfer pair is matched on import; the dividend is growth, not money added.
    assert_eq!(a.suggested_added(2025).unwrap(), 50_000);
    assert_eq!(a.suggested_added(2024).unwrap(), 0);
}
