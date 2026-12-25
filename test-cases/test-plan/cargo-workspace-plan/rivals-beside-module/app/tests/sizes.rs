#[test]
fn a_size_is_set() {
    assert!(engine::sizes::Limit::longest() > 0);
}
