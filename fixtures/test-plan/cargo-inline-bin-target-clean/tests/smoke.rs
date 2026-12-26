#[test]
fn smoke() {
    assert_eq!(include_str!("../src/signal.txt").trim(), "on");
}
