use super::*;
use sqlparser::ast::{SelectItem, Statement};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

#[test]
fn aggregate_filters_distinguish_local_projected_rows_and_nested_aliases() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/filter-ownership.sql"
    ));
    let stmts = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let [Statement::Query(query)] = stmts.as_slice() else {
        panic!("expected one saved SELECT");
    };
    let select = query.body.as_select().unwrap();
    let mut owners = WildcardOwners::default();
    owners.enter_select(select);
    let local: Vec<_> = select
        .projection
        .iter()
        .map(|item| {
            let SelectItem::UnnamedExpr(Expr::Function(function)) = item else {
                panic!("expected a filtered aggregate");
            };
            uses_local_row(function.filter.as_deref().unwrap(), &owners, None)
        })
        .collect();
    assert_eq!(
        local,
        [
            true, true, false, false, true, false, true, true, false, true, false, false, false,
            true, true, false, true, false, true, false, true, true, false, false, true, false,
            false, true, true, true, false, false, true, false, true
        ]
    );
}

#[test]
fn bare_columns_keep_wildcard_aggregates_local() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/bare-aggregate-ownership.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let [known, table, aliased_table] = statements.as_slice() else {
        panic!("expected three saved SELECTs");
    };
    for (statement, unknown_columns) in [(known, false), (table, true), (aliased_table, true)] {
        let Statement::Query(query) = statement else {
            panic!("expected a saved SELECT");
        };
        let outer = query.body.as_select().unwrap();
        let TableFactor::Derived { subquery, .. } = &outer.from[0].joins[0].relation else {
            panic!("expected a lateral query");
        };
        let local = subquery.body.as_select().unwrap();
        let mut owners = WildcardOwners::default();
        owners.enter_select(local);
        assert_eq!(owners.has_unknown_columns(), unknown_columns);
        for item in &local.projection {
            let SelectItem::UnnamedExpr(Expr::Function(function)) = item else {
                panic!("expected an aggregate call");
            };
            assert_eq!(owners.uses_outside_wildcard(function, None), Some(false));
        }
    }
}

#[test]
fn aggregate_filters_visit_composite_bases_and_subscripts() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/composite-filter-ownership.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let local: Vec<_> = statements
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected a saved SELECT");
            };
            let select = query.body.as_select().unwrap();
            let [SelectItem::UnnamedExpr(Expr::Subquery(inner))] = select.projection.as_slice()
            else {
                panic!("expected a scalar subquery");
            };
            let inner = inner.body.as_select().unwrap();
            let [SelectItem::UnnamedExpr(Expr::Function(function))] = inner.projection.as_slice()
            else {
                panic!("expected a filtered aggregate");
            };
            let mut owners = WildcardOwners::default();
            owners.enter_select(inner);
            uses_local_row(function.filter.as_deref().unwrap(), &owners, None)
        })
        .collect();
    assert_eq!(local, [false, true, true]);
}

#[test]
fn order_by_labels_resolve_scalar_outputs_through_visible_ctes() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-label-correlation/queries/sort-label-ctes.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let [Statement::Query(query)] = statements.as_slice() else {
        panic!("expected one saved SELECT");
    };
    let outer = query.body.as_select().unwrap();
    let [SelectItem::UnnamedExpr(Expr::Subquery(inner))] = outer.projection.as_slice() else {
        panic!("expected a scalar aggregate query");
    };
    let inner = inner.body.as_select().unwrap();
    let [SelectItem::UnnamedExpr(Expr::Function(function))] = inner.projection.as_slice() else {
        panic!("expected a filtered aggregate");
    };
    let mut owners = WildcardOwners::default();
    owners.enter_select(inner);
    assert!(!uses_local_row(
        function.filter.as_deref().unwrap(),
        &owners,
        None
    ));
}
