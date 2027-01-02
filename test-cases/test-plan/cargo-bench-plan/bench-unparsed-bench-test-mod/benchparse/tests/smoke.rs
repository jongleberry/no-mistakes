#[test]
fn smoke() {
    let _ = include_str!("../fixtures/data.txt");
    assert_eq!(benchparse::value(), 1);
}
