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

#[test]
fn table_factor_named_arguments_and_root_aggregate_scope_respect_depth() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/review-named-args-and-aggregates.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let [Statement::Query(named_arg), Statement::Query(nested_agg), Statement::Query(cmp_agg), Statement::Query(id_agg), ..] =
        statements.as_slice()
    else {
        panic!("expected saved SELECTs");
    };
    let named_select = named_arg.body.as_select().unwrap();
    let [SelectItem::UnnamedExpr(Expr::Function(count_fn))] = named_select.projection.as_slice()
    else {
        panic!("expected count(...) projection");
    };
    let mut named_owners = WildcardOwners::default();
    named_owners.enter_select(named_select);
    assert!(!current_argument(count_fn, &named_owners, None));

    let nested_select = nested_agg.body.as_select().unwrap();
    let mut current = WildcardOwners::default();
    current.enter_query(nested_agg);
    current.enter_select(nested_select);
    let Expr::Exists { subquery: mid, .. } =
        crate::idents::unwrap_expr(nested_select.selection.as_ref().unwrap())
    else {
        panic!("expected outer EXISTS");
    };
    let mid_select = mid.body.as_select().unwrap();
    current.enter_query(mid);
    current.enter_select(mid_select);
    let Expr::Exists {
        subquery: child, ..
    } = crate::idents::unwrap_expr(mid_select.selection.as_ref().unwrap())
    else {
        panic!("expected inner EXISTS");
    };
    let child_select = child.body.as_select().unwrap();
    current.enter_query(child);
    current.enter_select(child_select);
    let Expr::BinaryOp { left, .. } =
        crate::idents::unwrap_expr(child_select.having.as_ref().unwrap())
    else {
        panic!("expected HAVING count(x) > 0");
    };
    let Expr::Function(inner_agg) = left.as_ref() else {
        panic!("expected count(x)");
    };
    assert!(super::belongs_to_root_select(inner_agg, &current));

    fn fn_of(query: &sqlparser::ast::Query) -> &sqlparser::ast::Function {
        match &query.body.as_select().unwrap().projection[0] {
            SelectItem::UnnamedExpr(Expr::Function(function)) => function,
            _ => panic!("expected function projection"),
        }
    }
    assert!(!super::super::super::is_eager(fn_of(cmp_agg)));
    assert!(super::super::super::is_eager(fn_of(id_agg)));
}
