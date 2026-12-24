mod common;

#[test]
fn one_is_expected() {
    assert_eq!(demo::one(), common::expected());
}
