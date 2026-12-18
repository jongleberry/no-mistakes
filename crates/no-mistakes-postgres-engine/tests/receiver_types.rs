#[test]
fn pending_receiver_supports_external_struct_update() {
    use no_mistakes_postgres_engine::embedded::receiver_types::Pending;
    let pending = Pending {
        proven: [7].into(),
        ..Pending::default()
    };
    assert!(pending.proven.contains(&7));
}

#[test]
fn extraction_without_resolver_keeps_only_the_completed_capture() {
    use no_mistakes_postgres_engine::{extract_embedded_sql_from_source, EmbeddedSqlOptions};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-offset/fixture/silent-executors-review/deferred.ts",
    );
    let source = std::fs::read_to_string(&path).unwrap();
    let mut options = EmbeddedSqlOptions::configured("@db/psql", &[]);
    options.executor_type_names = vec!["TransactionQuery".into()];
    let facts = extract_embedded_sql_from_source(&path, &source, &options);
    assert_eq!(facts.calls.len(), 1);
    assert_eq!(facts.calls[0].line, 12);
}
