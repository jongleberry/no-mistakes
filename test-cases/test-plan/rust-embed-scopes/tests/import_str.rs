#[test]
fn ignores_path() {
    let data = include_str!("../src/str.sql");
    use std::stringify as include_str;
    assert!(!data.is_empty());
}
