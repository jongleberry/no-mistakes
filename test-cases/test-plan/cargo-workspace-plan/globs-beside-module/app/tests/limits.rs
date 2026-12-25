#[test]
fn limits_have_a_number() {
    assert!(engine::limits::longest() > 0);
}
