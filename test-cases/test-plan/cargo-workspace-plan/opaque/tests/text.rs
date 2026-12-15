#[test]
fn text() {
    let input = include_str!(concat!("../fixtures/", "data.txt"));
    assert!(!input.is_empty());
}
