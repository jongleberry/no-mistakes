// The re-export leads to `amount.rs`, which sorts before `lib.rs`.
use money::Amount;

#[test]
fn holds_the_value() {
    assert_eq!(Amount(3).0, 3);
    assert_eq!(Amount(3).doubled(), 6);
}
