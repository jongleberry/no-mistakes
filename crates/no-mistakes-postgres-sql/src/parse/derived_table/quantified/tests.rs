#[test]
fn quantified_values_keep_both_rows() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/sql-relations/view-quantified/source.sql"
    ));
    let statements = crate::parse::parse_postgres_sql(sql).expect("valid VALUES operands");
    assert_eq!(statements.len(), 2);
    for statement in statements {
        assert!(
            statement.to_string().contains("VALUES (1, 2), (3, 4)"),
            "{statement}"
        );
    }
}
