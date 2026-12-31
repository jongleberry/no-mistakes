#[test]
fn reads() {
    use std::fmt::*;
    let data = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/str.sql"));
    assert!(!data.is_empty());
}
