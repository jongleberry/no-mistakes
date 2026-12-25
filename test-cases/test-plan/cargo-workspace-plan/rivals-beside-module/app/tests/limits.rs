#[test]
fn a_limit_is_set() {
    assert!(engine::limits::Limit::longest() > 0);
}
