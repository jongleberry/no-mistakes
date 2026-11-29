use example_contracts;

#[test]
fn uses_explicit_crate_import() {
    assert!(example_contracts::ENABLED);
}
