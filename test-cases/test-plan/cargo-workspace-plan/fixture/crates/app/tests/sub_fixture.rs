const SAMPLE: &str = include_str!("../fixtures/sample/input.txt");

#[test]
fn test_fixture() {
    assert!(!SAMPLE.is_empty());
}
