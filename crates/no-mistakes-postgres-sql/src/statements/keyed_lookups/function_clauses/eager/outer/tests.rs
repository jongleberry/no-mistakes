use super::{current_argument, qualified_outer_argument, WildcardOwners};
use sqlparser::ast::{Expr, SelectItem, Statement};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

#[test]
fn wildcard_arguments_of_table_functions_follow_the_visible_owner() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/table-function-arguments.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let owners: Vec<_> = statements
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected a saved SELECT");
            };
            let mut select = query.body.as_select().unwrap();
            if let [SelectItem::UnnamedExpr(Expr::Subquery(inner))] = select.projection.as_slice() {
                select = inner.body.as_select().unwrap();
            }
            let [SelectItem::UnnamedExpr(Expr::Function(function))] = select.projection.as_slice()
            else {
                panic!("expected a function projection");
            };
            let mut current = WildcardOwners::default();
            current.enter_select(select);
            (
                qualified_outer_argument(function),
                current_argument(function, &current, None),
            )
        })
        .collect();
    assert_eq!(
        owners,
        [
            (true, true),
            (false, false),
            (true, true),
            (true, true),
            (true, true),
            (true, true)
        ]
    );
}

#[test]
fn bare_aggregate_arguments_follow_their_visible_input_columns() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/bare-outer-arguments.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let owners: Vec<_> = statements
        .iter()
        .map(|statement| {
            let Statement::Query(root) = statement else {
                panic!("expected one saved SELECT");
            };
            let [SelectItem::UnnamedExpr(Expr::Subquery(inner))] =
                root.body.as_select().unwrap().projection.as_slice()
            else {
                panic!("expected a scalar subquery");
            };
            let select = inner.body.as_select().unwrap();
            let [SelectItem::UnnamedExpr(Expr::Function(function))] = select.projection.as_slice()
            else {
                panic!("expected an aggregate");
            };
            let mut current = WildcardOwners::default();
            current.enter_select(select);
            (
                qualified_outer_argument(function),
                current_argument(function, &current, None),
            )
        })
        .collect();
    assert_eq!(
        owners,
        [
            (true, false),
            (true, false),
            (true, true),
            (true, true),
            (true, true),
            (true, true),
            (true, true),
            (true, false),
            (true, false),
            (true, false),
            (true, true),
            (false, false),
            (false, false),
            (false, false),
            (false, false),
            (true, false),
            (false, false)
        ]
    );
}
