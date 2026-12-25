use money::rounding::round_up;
use money::Amount;

#[test]
fn rounds_an_amount() {
    assert_eq!(round_up(Amount(3).0), 4);
}
