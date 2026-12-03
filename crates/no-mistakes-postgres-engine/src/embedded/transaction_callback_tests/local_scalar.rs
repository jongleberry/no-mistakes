use super::*;

#[test]
fn captured_transaction_sql_preserves_immutable_scalar_local() {
    let path = crate::test_support::fixture_root("postgres-transaction-callbacks")
        .join("captured-local-scalar.ts");
    let source = std::fs::read_to_string(&path).expect("fixture");
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["beginTransaction".into()], &[])
        .with_transaction_executor_types(&["TransactionQuery".into()])
        .with_trusted_sql_tags(&[crate::TrustedSqlTag {
            module: "@example/db".into(),
            name: "sql".into(),
        }]);
    options.track_transaction_helpers = true;
    let calls = extract_embedded_sql_from_source(&path, &source, &options).calls;
    let [lock, write] = calls.as_slice() else {
        panic!("expected two calls: {calls:?}");
    };
    let [(_, _, lock_origin)] = lock.bound_value_origins.as_slice() else {
        panic!("expected the lock bind origin: {lock:?}");
    };
    let [(_, _, write_origin)] = write.bound_value_origins.as_slice() else {
        panic!("expected the write bind origin: {write:?}");
    };
    assert_eq!(lock_origin, write_origin);
}
