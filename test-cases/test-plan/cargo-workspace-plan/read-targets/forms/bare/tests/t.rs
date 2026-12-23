use std::fs::read_to_string;

#[test]
fn guard() {
    let source = read_to_string(&concat!(env!("CARGO_MANIFEST_DIR"), "/../../core/src/price.rs")).unwrap();
    assert!(source.contains("total"));
}
