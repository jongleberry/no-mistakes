#[test]
fn the_clock_ticks() {
    assert!(engine::clock::ticks() > 0);
}
