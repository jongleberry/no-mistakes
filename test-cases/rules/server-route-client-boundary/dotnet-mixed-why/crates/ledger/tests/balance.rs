#[test]
fn balance_starts_empty() {
    assert_eq!(ledger::balance(), 0);
}
