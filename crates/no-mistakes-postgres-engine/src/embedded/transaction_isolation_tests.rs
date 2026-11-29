use super::{extract_embedded_sql_from_source, EmbeddedSqlOptions};

#[test]
fn pending_relative_executor_keeps_proven_transaction_isolation() {
    use no_mistakes_postgres_sql::statement_facts::SqlIsolation;
    let path = super::tests::fixture("transaction-pending-isolation.ts");
    let source = super::tests::read_fixture("transaction-pending-isolation.ts");
    let mut options = EmbeddedSqlOptions::configured("@example/db", &["query".into()])
        .with_scoped_executors(&["beginTransaction".into()], &[])
        .with_executor_option_properties(&["transaction".into()]);
    options.track_transaction_helpers = true;
    let facts = extract_embedded_sql_from_source(&path, &source, &options);
    let [pending] = facts.pending_relative.calls.as_slice() else {
        panic!("expected one pending relative executor: {facts:?}");
    };
    assert!(pending.call.executor_transaction_known);
    assert!(pending.call.transaction_id.is_some());
    assert_eq!(
        pending.call.transaction_isolation,
        SqlIsolation::Serializable
    );
}
