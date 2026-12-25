include!("support/limits.rs");

#[test]
fn the_limit_is_not_zero() {
    assert_ne!(LIMIT, 0);
}
