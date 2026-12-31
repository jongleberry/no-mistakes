#[test]
fn bytes() {
    let data = include_bytes!("../src/read.sql");
    assert!(!data.is_empty());
}
