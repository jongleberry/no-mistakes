extern crate example_contracts as subject;

#[test]
fn uses_the_extern_crate_alias() {
    assert!(subject::ENABLED);
}
