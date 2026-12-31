#[test]
fn manifest() {
    let data = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/read.sql"));
    assert!(!data.is_empty());
}
