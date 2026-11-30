#[path = "../support/helpers.rs"]
mod helpers;

#[test]
fn references_only_a_test_helper() {
    assert_eq!(helpers::VALUE, 1);
}
