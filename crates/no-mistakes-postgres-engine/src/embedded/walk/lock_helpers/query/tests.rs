use super::ends_standalone_transaction;

#[test]
fn chaining_ends_the_old_transaction_but_a_savepoint_rollback_does_not() {
    assert!(ends_standalone_transaction("COMMIT AND CHAIN"));
    assert!(ends_standalone_transaction("ROLLBACK AND CHAIN"));
    assert!(!ends_standalone_transaction("ROLLBACK TO SAVEPOINT sample"));
}
