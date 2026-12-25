#[test]
fn the_clock_ticks() {
    assert!(app::clock::ticks() > 0);
}
