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
fn extraction_without_resolver_keeps_proven_completed_reads() {
    use no_mistakes_postgres_engine::{extract_embedded_sql_from_source, EmbeddedSqlOptions};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-offset/fixture/silent-executors-review/deferred.ts",
    );
    let source = std::fs::read_to_string(&path).unwrap();
    let mut options = EmbeddedSqlOptions::configured("@db/psql", &[]);
    options.executor_type_names = vec!["TransactionQuery".into()];
    let facts = extract_embedded_sql_from_source(&path, &source, &options);
    assert_eq!(
        facts.calls.iter().map(|call| call.line).collect::<Vec<_>>(),
        [12, 18]
    );
}

#[test]
fn reference_order_keeps_completed_reads() {
    use no_mistakes_postgres_engine::{extract_embedded_sql_from_source, EmbeddedSqlOptions};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-offset/fixture/reference-order/reference.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut options = EmbeddedSqlOptions::configured("@db/psql", &[]);
    options.executor_type_names = vec!["TransactionQuery".into()];
    let facts = extract_embedded_sql_from_source(&path, &source, &options);
    assert_eq!(
        facts.calls.iter().map(|call| call.line).collect::<Vec<_>>(),
        [7, 16, 28, 36]
    );
}

#[test]
fn default_delete_and_rebound_reads_stay_unproven() {
    use no_mistakes_postgres_engine::{extract_embedded_sql_from_source, EmbeddedSqlOptions};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-offset/fixture/silent-executors-review/reference-effects.ts",
    );
    let source = std::fs::read_to_string(&path).unwrap();
    let mut options = EmbeddedSqlOptions::configured("@db/psql", &[]);
    options.executor_type_names = vec!["TransactionQuery".into()];
    let facts = extract_embedded_sql_from_source(&path, &source, &options);
    assert!(facts.calls.is_empty());
    assert_eq!(facts.unproven_member_queries.len(), 3);
}

#[test]
fn immediate_write_only_reaches_repeated_reads() {
    use no_mistakes_postgres_engine::{extract_embedded_sql_from_source, EmbeddedSqlOptions};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-offset/fixture/immediate-write.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let mut options = EmbeddedSqlOptions::configured("@db/psql", &[]);
    options.executor_type_names = vec!["TransactionQuery".into()];
    let facts = extract_embedded_sql_from_source(&path, &source, &options);
    assert_eq!(
        facts.calls.iter().map(|call| call.line).collect::<Vec<_>>(),
        [6, 15]
    );
}
