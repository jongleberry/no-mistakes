#[test]
fn limits_have_a_number() {
    assert!(engine::audio::limits::longest() > 0);
}
