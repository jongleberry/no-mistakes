#[test]
fn smoke() {
    let _ = include_str!("../fixtures/data.txt");
    assert_eq!(flattest::value(), 1);
}
