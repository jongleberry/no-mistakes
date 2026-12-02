use super::{plain_output, select_item_expr};
use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

#[test]
fn aggregate_ownership_respects_ordering_and_derived_input_visibility() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/queries/ordered-wildcard.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let per_input_row: Vec<_> = statements
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected a saved SELECT");
            };
            let projection = &query.body.as_select().unwrap().projection;
            plain_output(select_item_expr(&projection[0]).unwrap())
        })
        .collect();
    assert_eq!(per_input_row, [true, false]);
}

#[test]
fn only_aggregates_owned_by_the_empty_select_preserve_a_global_output() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/ordered-set-ownership.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let global_output: Vec<_> = statements
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected a saved SELECT");
            };
            super::global_aggregate_output(query.body.as_select().unwrap(), &[])
        })
        .collect();
    assert_eq!(global_output, [true, true, false, false]);
}
#[test]
fn expanded_wildcard_labels_do_not_count_as_bare_filter_inputs() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/filter-wildcard-labels.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let per_row: Vec<_> = statements
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected one saved SELECT");
            };
            let projection = &query.body.as_select().unwrap().projection;
            plain_output(select_item_expr(&projection[0]).unwrap())
        })
        .collect();
    assert_eq!(per_row, [false, false, true, true, true, false]);
}
