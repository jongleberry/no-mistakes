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
    assert!(!super::has_scoped_reference(
        count_fn,
        super::ReferenceScope::Visible(&named_owners, None),
    ));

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

#[test]
fn outer_cte_order_group_labels_and_nested_wildcards_scope_correctly() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/outer-cte-labels-and-wildcards.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let query = |index: usize| match &statements[index] {
        Statement::Query(query) => query,
        _ => panic!("expected SELECT"),
    };
    fn fn_of(query: &sqlparser::ast::Query) -> &sqlparser::ast::Function {
        match &query.body.as_select().unwrap().projection[0] {
            SelectItem::UnnamedExpr(Expr::Function(function)) => function,
            _ => panic!("expected function projection"),
        }
    }
    assert!(!super::qualified_outer_argument(fn_of(query(0))));
    assert!(super::qualified_outer_argument(fn_of(query(1))));
    assert!(!super::qualified_outer_argument(fn_of(query(2))));
    let len = statements.len();
    assert!(!super::qualified_outer_argument(fn_of(query(len - 3))));
    assert!(!super::qualified_outer_argument(fn_of(query(len - 2))));
    assert!(super::qualified_outer_argument(fn_of(query(len - 1))));

    let nested_fn = |index: usize| {
        let outer_query = query(index);
        let outer_select = outer_query.body.as_select().unwrap();
        let Expr::Subquery(mid_query) =
            crate::idents::unwrap_expr(match &outer_select.projection[0] {
                SelectItem::UnnamedExpr(expr) => expr,
                _ => panic!("expected subquery projection"),
            })
        else {
            panic!("expected middle subquery");
        };
        let mid_select = mid_query.body.as_select().unwrap();
        let mut owners = WildcardOwners::default();
        owners.enter_query(outer_query);
        owners.enter_select(outer_select);
        owners.enter_query(mid_query);
        owners.enter_select(mid_select);
        let mut mid_only = WildcardOwners::default();
        mid_only.enter_query(mid_query);
        mid_only.enter_select(mid_select);
        (fn_of(mid_query), owners, mid_only)
    };
    let (fn3, owners3, mid3) = nested_fn(3);
    assert!(super::belongs_to_root_select(fn3, &owners3));
    assert!(!super::belongs_to_current_select(fn3, &mid3));

    let (fn4, owners4, mid4) = nested_fn(4);
    assert!(super::belongs_to_root_select(fn4, &owners4));
    assert!(!super::belongs_to_current_select(fn4, &mid4));

    let (fn5, owners5, mid5) = nested_fn(5);
    assert!(!super::belongs_to_root_select(fn5, &owners5));
    assert!(super::belongs_to_current_select(fn5, &mid5));

    let wrapped_outer = query(6);
    let sqlparser::ast::SetExpr::Query(wrapped_inner) = wrapped_outer.body.as_ref() else {
        panic!("expected parenthesized query");
    };
    let wrapped_select = wrapped_inner.body.as_select().unwrap();
    let wrapped_fn = fn_of(wrapped_inner);
    let mut wrapped_owners = WildcardOwners::default();
    wrapped_owners.enter_query(wrapped_outer);
    wrapped_owners.enter_query(wrapped_inner);
    wrapped_owners.enter_select(wrapped_select);
    assert!(!super::belongs_to_root_select(
        wrapped_fn,
        &WildcardOwners::default()
    ));
    assert!(!super::belongs_to_root_select(wrapped_fn, &wrapped_owners));

    let exists_outer = query(7);
    let exists_select = exists_outer.body.as_select().unwrap();
    let Expr::Exists {
        subquery: child, ..
    } = crate::idents::unwrap_expr(exists_select.selection.as_ref().unwrap())
    else {
        panic!("expected EXISTS");
    };
    let child_select = child.body.as_select().unwrap();
    let Expr::BinaryOp { left, .. } =
        crate::idents::unwrap_expr(child_select.having.as_ref().unwrap())
    else {
        panic!("expected HAVING");
    };
    let Expr::Function(having_fn) = left.as_ref() else {
        panic!("expected count(outer_t.*)");
    };
    let mut exists_owners = WildcardOwners::default();
    exists_owners.enter_query(exists_outer);
    exists_owners.enter_select(exists_select);
    exists_owners.enter_query(child);
    exists_owners.enter_select(child_select);
    assert!(super::belongs_to_root_select(having_fn, &exists_owners));
}

#[test]
fn aggregate_classification_preserves_unknown_operator_result_types() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-label-correlation/queries/aggregate-operator-result-types.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let eager: Vec<_> = statements
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected a saved SELECT");
            };
            match &query.body.as_select().unwrap().projection[0] {
                SelectItem::UnnamedExpr(Expr::Function(function)) => {
                    super::super::super::is_eager(function)
                }
                _ => panic!("expected an aggregate projection"),
            }
        })
        .collect();
    assert_eq!(eager, [true, false, false, false, false, false, false]);
}
