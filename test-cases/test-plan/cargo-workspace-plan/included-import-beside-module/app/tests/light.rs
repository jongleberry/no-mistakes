#[test]
fn light_has_a_level() {
    assert!(engine::hub::light::level() > 0);
}
