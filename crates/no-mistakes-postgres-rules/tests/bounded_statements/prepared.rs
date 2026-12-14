#[test]
fn rejected_prepared_transitions_keep_catalog_reads_visible() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/sql/temporary-prepared-validation.sql"
    ));
    assert_eq!(
        no_mistakes_postgres_engine::parse_postgres_sql(sql)
            .unwrap()
            .len(),
        27
    );
}
