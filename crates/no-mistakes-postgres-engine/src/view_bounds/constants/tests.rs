use super::columns;
use super::values::ColumnValue;
use sqlparser::ast::Statement;

#[test]
fn a_cte_constant_needs_an_unambiguous_local_projection() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/catalog-logical-scope/cte-projection.sql"
    ));
    let statements = crate::parse_postgres_sql(sql).unwrap();
    let values = statements
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected a saved query");
            };
            let cte = &query.with.as_ref().unwrap().cte_tables[0];
            columns(&cte.query, &[], &cte.alias.columns).map(|columns| match &columns["ceiling"] {
                ColumnValue::Single(expr) | ColumnValue::Multi(expr) => expr.to_string(),
            })
        })
        .collect::<Vec<_>>();

    assert_eq!(values, [None, None, Some("42".into())]);
}
