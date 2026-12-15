use crate::common;

#[test]
fn test_a() {
    assert_eq!(common::shared_val(), 1);
}
