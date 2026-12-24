include!("support/limits.rs");

#[test]
fn one_is_within_the_limit() {
    assert!(demo::one() <= LIMIT);
}
