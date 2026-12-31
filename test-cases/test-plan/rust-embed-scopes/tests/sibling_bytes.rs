#[test]
fn sibling() {
    let data = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "-data/bytes.sql"));
    assert!(!data.is_empty());
}
