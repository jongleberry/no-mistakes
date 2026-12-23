use std::fs;
use std::path::Path;

#[test]
fn guard() {
    let source = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../core").join("src/price.rs")).unwrap();
    assert!(source.contains("total"));
}
