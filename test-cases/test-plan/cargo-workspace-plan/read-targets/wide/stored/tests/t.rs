#[test]
fn guard() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../core/src/price.rs");
    std::fs::read_to_string(path).unwrap();
}
