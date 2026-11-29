use super::{SqlIsolation, SqlIsolationChanges};

#[test]
fn recovered_transaction_controls_without_locations_make_isolation_uncertain() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-lock-reason/fixture/isolation/sql/recovery.sql"
    ));
    let statements: Vec<_> = crate::parse::parse_postgres_sql_with_function_sources(sql)
        .into_iter()
        .map(|statement| statement.statement)
        .collect();
    let changes = SqlIsolationChanges::collect(&statements, None);
    assert_eq!(
        changes.at(4, 1, Some(SqlIsolation::Serializable)),
        SqlIsolation::Unknown
    );
    assert_eq!(changes.after_call(), Some(SqlIsolation::Unknown));
}
