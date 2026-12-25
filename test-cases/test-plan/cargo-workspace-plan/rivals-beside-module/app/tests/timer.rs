#[test]
fn a_timer_starts() {
    assert!(engine::timer::start() > 0);
}
