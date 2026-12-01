#[test]
fn uses_exported_macro() {
    assert_eq!(example_contracts::answer!(), 42);
}
