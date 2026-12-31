#[test]
fn sibling() {
    let data = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "-data/str.sql"));
    assert!(!data.is_empty());
}
