#[test]
fn guard() {
    let source = std::fs::read(format!("{}/../../core/src/price.rs", env!("CARGO_MANIFEST_DIR"))).unwrap();
    assert!(!source.is_empty());
}
