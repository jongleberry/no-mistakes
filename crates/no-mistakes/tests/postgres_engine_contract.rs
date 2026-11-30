use no_mistakes::codebase::postgres::{
    extract_executed_postgres_sql_with_imports, EmbeddedSqlOptions, ExecutedPostgresSource,
};

#[test]
fn executed_sql_projects_engine_facts_into_source_results() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/embedded/closed-identifiers-exported-flat.ts"
    ));
    let results = extract_executed_postgres_sql_with_imports(
        &[ExecutedPostgresSource {
            file_name: "closed-identifiers-exported-flat.ts".into(),
            source: source.into(),
        }],
        &EmbeddedSqlOptions::configured("@example/db", &[]),
        &[],
    )
    .unwrap();

    assert_eq!(results.len(), 3);
    for (sql, relation) in results.iter().zip(["app.users", "app.posts"]) {
        assert!(sql.complete, "{sql:#?}");
        assert!(
            sql.sql_text.as_deref().unwrap().contains(relation),
            "{sql:#?}"
        );
    }
    assert!(!results[2].complete, "{:#?}", results[2]);
}
