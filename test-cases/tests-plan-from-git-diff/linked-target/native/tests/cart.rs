#[path = "../alias/price.rs"]
mod cost;
#[test]
fn check() { assert_eq!(cost::PRICE, 1); }
