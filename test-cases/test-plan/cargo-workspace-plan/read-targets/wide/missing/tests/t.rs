#[test]
fn guard() {
    assert!(std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../core/src/gone.rs")).is_err());
}
