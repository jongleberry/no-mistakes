#[test]
fn timers_have_a_number() {
    assert!(engine::timers::tick() > 0);
}
