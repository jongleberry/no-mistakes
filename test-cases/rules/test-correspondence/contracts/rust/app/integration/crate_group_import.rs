use example_contracts::{self, ENABLED};

#[test]
fn uses_the_crate_from_a_group_import() {
    assert_eq!(example_contracts::ENABLED, ENABLED);
}
