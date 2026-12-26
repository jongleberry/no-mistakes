#[test]
fn merge_joins_retains_action_and_source() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/sql-relations/merge-joins/source.sql"
    ));
    let statements = crate::parse::parse_postgres_sql(sql).expect("valid MERGE");
    assert_eq!(statements.len(), 2);
    assert!(statements[0].to_string().contains("JOIN iris_prices"));
    assert!(statements[1].to_string().contains("THEN DELETE"));
}
