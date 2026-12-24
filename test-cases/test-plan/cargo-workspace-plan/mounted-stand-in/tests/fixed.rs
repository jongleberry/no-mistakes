use demo::STEP;

#[path = "../src/clock_fixed.rs"]
mod clock;

#[test]
fn the_clock_stands_still() {
    assert_eq!(clock::now(), 7);
}
