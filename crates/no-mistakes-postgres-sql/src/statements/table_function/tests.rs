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

#[test]
fn unnest_whole_row_alias_requires_one_builtin_argument() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/unnest-row-aliases.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let can_expose: Vec<_> = statements
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected a saved SELECT");
            };
            super::could_expose_unnest_alias(&query.body.as_select().unwrap().from[0].relation)
        })
        .collect();
    assert_eq!(can_expose, [true, false, true, false, false]);
}

#[test]
fn table_function_signature_types_cover_supported_and_rejected_forms() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/table-function-signatures.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let columns: Vec<_> = statements
        .iter()
        .filter_map(|statement| {
            let Statement::Query(query) = statement else {
                assert!(matches!(statement, Statement::CreateFunction(_)));
                return None;
            };
            let [TableWithJoins { relation, .. }] = query.body.as_select().unwrap().from.as_slice()
            else {
                panic!("expected one function source");
            };
            Some(scalar_factor_columns(relation))
        })
        .collect();
    let names = |cols: &[&str]| Some(cols.iter().map(ToString::to_string).collect());
    assert_eq!(
        columns,
        [
            names(&["generate_series"]),
            None,
            names(&["generate_series"]),
            None,
            names(&["generate_subscripts"]),
            names(&["generate_subscripts"]),
            None,
            names(&["string_to_table"]),
            None,
            names(&["string_to_table"]),
            None,
            names(&["jsonb_path_query"]),
            None,
            None,
            names(&["jsonb_path_query"]),
            names(&["jsonb_path_query_tz"]),
            None,
            None,
            None,
            None,
            None,
            None,
            names(&["key", "value"]),
            None,
            names(&["regexp_matches"]),
            None,
            None,
            None,
            names(&["generate_series"]),
            None,
            None,
            names(&["generate_subscripts"]),
            names(&["generate_subscripts"]),
            names(&["generate_subscripts"]),
            names(&["generate_subscripts"]),
            None,
            None,
            None,
            None,
        ]
    );
}
