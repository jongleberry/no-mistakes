#[test]
fn guard() {
    let source = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../core").join("src/price.rs")).unwrap();
    assert!(source.contains("total"));
}
