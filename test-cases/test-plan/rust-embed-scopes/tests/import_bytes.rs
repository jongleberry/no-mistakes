#[test]
fn ignores_path() {
    let data = include_bytes!("../src/bytes.sql");
    use std::stringify as include_bytes;
    assert!(!data.is_empty());
}
