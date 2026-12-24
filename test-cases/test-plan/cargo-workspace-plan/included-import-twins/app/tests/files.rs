#[test]
fn a_name_has_a_limit() {
    assert!(engine::files::names::longest() > 0);
}
