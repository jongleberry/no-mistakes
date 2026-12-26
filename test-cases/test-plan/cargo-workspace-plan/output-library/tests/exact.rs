#[test]
fn exact() {
    assert_eq!(include_str!("../fixtures/data.txt").trim(), "from disk");
}
