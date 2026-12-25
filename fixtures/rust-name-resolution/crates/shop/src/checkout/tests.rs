use super::*;

#[test]
fn totals() {
    assert_eq!(total(&StockLevel(2)), 10);
}

#[test]
fn prices() {
    assert_eq!(price_of(1), 5);
}
