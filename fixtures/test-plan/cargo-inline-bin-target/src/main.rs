fn main() {}

#[test]
fn spark() {
    assert_eq!(include_str!("signal.txt").trim(), "on");
}
