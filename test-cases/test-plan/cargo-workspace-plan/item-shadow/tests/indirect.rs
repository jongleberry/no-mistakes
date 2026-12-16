use subject::include;
include!("common/shared.rs");

#[test]
fn indirect() {
    assert_eq!(value(), "hello\n");
}
