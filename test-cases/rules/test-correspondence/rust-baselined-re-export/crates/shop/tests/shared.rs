// The helper hides the other crate from the written paths of this test.
mod support;
use support::Amount;

#[test]
fn holds_the_value() {
    assert_eq!(Amount(5).0, 5);
}
