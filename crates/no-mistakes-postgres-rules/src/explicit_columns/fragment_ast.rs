use no_mistakes_postgres_sql::idents::{ident_key, relation_part_key};
use no_mistakes_postgres_sql::star_projection::{keeps_narrowing, narrowed_ctes, query_order};
use sqlparser::ast::{OrderByExpr, Query, Select, SetExpr, SetOperator, Statement};

mod dml;
mod exprs;
mod factors;
mod items;
mod merge;
mod row_wildcard;
pub(super) mod types;
use dml::{collect_delete, collect_insert, collect_table_expr, collect_update};
use exprs::walk_subqueries;
use factors::{collect_rels, collect_select_rels, extend_outer, order_subqueries};
use items::collect_select_items;
pub(super) use types::{FragmentStar, Rel, Scope};

pub(super) use no_mistakes_postgres_sql::star_projection::SYNTHETIC_TARGET;

pub(super) fn collect_statements(
    statements: &[Statement],
    in_exists: bool,
    out: &mut Vec<FragmentStar>,
) {
    collect_statements_with(statements, in_exists, true, out);
}

pub(super) fn collect_statements_with(
    statements: &[Statement],
    in_exists: bool,
    narrow: bool,
    out: &mut Vec<FragmentStar>,
) {
    let scope = Scope {
        ctes: &[],
        outer_rels: &[],
        narrow,
    };
    for statement in statements {
        collect_statement(statement, scope, in_exists, out);
    }
}

fn collect_statement(
    statement: &Statement,
    scope: Scope<'_>,
    in_exists: bool,
    out: &mut Vec<FragmentStar>,
) {
    match statement {
        Statement::Query(query) => collect_query(query, scope, in_exists, out),
        Statement::Insert(insert) => collect_insert(insert, scope, out),
        Statement::Update(update) => collect_update(update, scope, out),
        Statement::Merge(merge) => merge::collect(merge, scope, out),
        Statement::Delete(delete) => collect_delete(delete, scope, out),
        Statement::Explain { statement, .. } => collect_statement(statement, scope, false, out),
        _ => {}
    }
}

pub(super) fn collect_query(
    query: &Query,
    scope: Scope<'_>,
    in_exists: bool,
    out: &mut Vec<FragmentStar>,
) {
    collect_query_projection(query, scope, in_exists, false, &[], out);
}

fn collect_query_projection(
    query: &Query,
    scope: Scope<'_>,
    in_exists: bool,
    narrowed: bool,
    outer_order: &[OrderByExpr],
    out: &mut Vec<FragmentStar>,
) {
    let mut ctes = scope.ctes.to_vec();
    if let Some(with) = &query.with {
        if with.recursive {
            for cte in &with.cte_tables {
                ctes.push(ident_ref(&cte.alias.name));
            }
        }
        let narrowed_ctes = if scope.narrow {
            narrowed_ctes(query, narrowed, outer_order)
        } else {
            Default::default()
        };
        for cte in &with.cte_tables {
            let cte_scope = Scope {
                ctes: &ctes,
                ..scope
            };
            collect_query_projection(
                &cte.query,
                cte_scope,
                false,
                narrowed_ctes.contains(&ident_key(&cte.alias.name)),
                &[],
                out,
            );
            if !with.recursive {
                ctes.push(ident_ref(&cte.alias.name));
            }
        }
    }
    let body_scope = Scope {
        ctes: &ctes,
        ..scope
    };
    let order = query_order(query);
    let merged: Vec<OrderByExpr> = order.iter().chain(outer_order).cloned().collect();
    let set_order = if outer_order.is_empty() {
        order
    } else {
        &merged
    };
    let simple_rels = collect_set(&query.body, body_scope, in_exists, narrowed, set_order, out);
    order_subqueries(order, &simple_rels, body_scope, out);
}

fn collect_set(
    expr: &SetExpr,
    scope: Scope<'_>,
    in_exists: bool,
    narrowed: bool,
    order: &[OrderByExpr],
    out: &mut Vec<FragmentStar>,
) -> Vec<Rel> {
    match expr {
        SetExpr::Select(select) => {
            return collect_select(select, scope, in_exists, narrowed, order, out)
        }
        SetExpr::Query(query) => {
            collect_query_projection(query, scope, in_exists, narrowed, order, out);
        }
        SetExpr::Insert(stmt)
        | SetExpr::Update(stmt)
        | SetExpr::Delete(stmt)
        | SetExpr::Merge(stmt) => {
            collect_statement(stmt, scope, false, out);
        }
        SetExpr::SetOperation {
            op,
            set_quantifier,
            left,
            right,
        } => {
            let narrowed = narrowed && keeps_narrowing(op, set_quantifier);
            let child_exists =
                in_exists && !matches!(op, SetOperator::Intersect | SetOperator::Except);
            collect_set(left, scope, child_exists, narrowed, &[], out);
            collect_set(right, scope, child_exists, narrowed, &[], out);
        }
        SetExpr::Table(table) if !in_exists => collect_table_expr(table, scope.ctes, out),
        SetExpr::Values(values) => {
            values
                .rows
                .iter()
                .flat_map(|row| row.iter())
                .for_each(|e| walk_subqueries(e, scope, out));
        }
        _ => {}
    }
    Vec::new()
}

fn collect_select(
    select: &Select,
    scope: Scope<'_>,
    in_exists: bool,
    narrowed: bool,
    order: &[OrderByExpr],
    out: &mut Vec<FragmentStar>,
) -> Vec<Rel> {
    let rels = collect_select_rels(select, scope, narrowed, order, out);
    if !in_exists {
        collect_select_items(select, narrowed, &rels, scope, out);
    }
    let child_outer = extend_outer(&rels, scope.outer_rels);
    let child_scope = Scope {
        outer_rels: &child_outer,
        ..scope
    };
    for expr in select
        .selection
        .iter()
        .chain(select.having.iter())
        .chain(select.qualify.iter())
        .chain(select.prewhere.iter())
    {
        walk_subqueries(expr, child_scope, out);
    }
    rels
}

fn ident_ref(ident: &sqlparser::ast::Ident) -> String {
    relation_part_key(&ident_key(ident))
}
