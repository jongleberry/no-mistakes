#[test]
fn smoke() {
    let _ = include_str!("../fixtures/data.txt");
    assert_eq!(nestedparse::value(), 1);
}
