use super::super::{predicates::Identity, value::PlaceholderPositions, SqlSelectFact};
use super::projection::policy;
use super::stars::StarScope;
use super::WalkScope;
use sqlparser::ast::{Expr, Query, Visit};

pub(in crate::statements) fn collect_query_at(
    sql: &str,
    query: &Query,
    ctes: &[String],
    in_insert_select: bool,
    in_exists: bool,
    positions: PlaceholderPositions<'_>,
    out: &mut Vec<SqlSelectFact>,
) {
    collect_query_with_outer(
        sql,
        query,
        ctes,
        (in_insert_select, in_exists),
        &[],
        positions,
        out,
    );
}

pub(in crate::statements) fn collect_query_with_outer(
    sql: &str,
    query: &Query,
    ctes: &[String],
    (in_insert_select, in_exists): (bool, bool),
    outer_scopes: &[StarScope],
    positions: PlaceholderPositions<'_>,
    out: &mut Vec<SqlSelectFact>,
) {
    let scope = WalkScope {
        sql,
        ctes,
        in_insert_select,
        outer_scopes,
    };
    super::collector::collect_query_projected_with_outer(
        query,
        scope,
        in_exists,
        policy(positions, &Identity),
        out,
    );
}

pub(in crate::statements) fn walk_expr_with_outer(
    sql: &str,
    expr: &Expr,
    ctes: &[String],
    in_insert_select: bool,
    outer_scopes: &[StarScope],
    positions: PlaceholderPositions<'_>,
    out: &mut Vec<SqlSelectFact>,
) {
    let scope = WalkScope {
        sql,
        ctes,
        in_insert_select,
        outer_scopes,
    };
    super::nested::walk_expr_projected(expr, scope, policy(positions, &Identity), out);
}

pub(in crate::statements) fn walk_node_with_outer<T: Visit>(
    sql: &str,
    node: &T,
    ctes: &[String],
    in_insert_select: bool,
    outer_scopes: &[StarScope],
    positions: PlaceholderPositions<'_>,
    out: &mut Vec<SqlSelectFact>,
) {
    let scope = WalkScope {
        sql,
        ctes,
        in_insert_select,
        outer_scopes,
    };
    super::nested::walk_node_projected(node, scope, policy(positions, &Identity), out);
}
