#[test]
fn smoke() {
    let _ = include_str!("../fixtures/data.txt");
    assert_eq!(targetparse::value(), 1);
}
