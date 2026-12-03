use super::scalar_factor_columns;
use sqlparser::ast::{Statement, TableWithJoins};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

#[test]
fn builtin_table_function_layout_requires_a_supported_arity() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/table-function-layouts.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let columns: Vec<_> = statements
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected a saved SELECT");
            };
            let [TableWithJoins { relation, .. }] = query.body.as_select().unwrap().from.as_slice()
            else {
                panic!("expected one function source");
            };
            scalar_factor_columns(relation)
        })
        .collect();
    let names = |columns: &[&str]| Some(columns.iter().map(ToString::to_string).collect());
    assert_eq!(
        columns,
        [
            names(&["series", "position"]),
            names(&["subscript"]),
            names(&["value"]),
            names(&["element"]),
            names(&["part"]),
            names(&["field", "ordinality"]),
            None,
            None,
        ],
    );
}

#[test]
fn json_each_and_incompatible_builtin_argument_signatures() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/sql/review-json-each.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let columns: Vec<_> = statements[..10]
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected a saved SELECT");
            };
            let [TableWithJoins { relation, .. }] = query.body.as_select().unwrap().from.as_slice()
            else {
                panic!("expected one function source");
            };
            scalar_factor_columns(relation)
        })
        .collect();
    let names = |cols: &[&str]| Some(cols.iter().map(ToString::to_string).collect());
    assert_eq!(
        columns,
        [
            names(&["key", "value"]),
            names(&["key", "value"]),
            names(&["key", "value"]),
            names(&["key", "value"]),
            names(&["key", "value"]),
            None,
            None,
            None,
            None,
            names(&["generate_series"]),
        ]
    );
}
