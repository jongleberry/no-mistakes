#[test]
fn bytes() {
    let input = include_bytes!(concat!("../fixtures/", "data.txt"));
    assert!(!input.is_empty());
}
