#[test]
fn reads() {
    use std::fmt::*;
    let data = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/bytes.sql"));
    assert!(!data.is_empty());
}
