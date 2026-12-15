use super::super::select::StarScope;
use super::SqlSelectFact;
use sqlparser::ast::{Expr, TableFactor};

pub(super) fn walk_factor(
    sql: &str,
    factor: &TableFactor,
    ctes: &[String],
    prefix: &mut StarScope,
    selects: &mut Vec<SqlSelectFact>,
    positions: super::super::value::PlaceholderPositions<'_>,
) {
    match factor {
        TableFactor::Derived {
            lateral, subquery, ..
        } => {
            let sub_outer = if *lateral {
                StarScope::with_outer(prefix.clone(), &[])
            } else {
                Vec::new()
            };
            super::super::select::collect_query_with_outer(
                sql,
                subquery,
                ctes,
                (false, false),
                &sub_outer,
                positions,
                selects,
            );
            prefix.push_factor(factor, ctes);
        }
        TableFactor::NestedJoin {
            table_with_joins,
            alias,
        } => {
            let before = prefix.snapshot();
            super::side_queries::walk_peer_tables(
                sql,
                std::slice::from_ref(table_with_joins),
                ctes,
                prefix,
                selects,
                positions,
            );
            if let Some(alias) = alias {
                prefix.apply_join_alias(before, alias);
            }
        }
        TableFactor::UNNEST { array_exprs, .. } => {
            let outer = StarScope::with_outer(prefix.clone(), &[]);
            walk_table_exprs(sql, array_exprs, ctes, &outer, positions, selects);
            prefix.push_factor(factor, ctes);
        }
        TableFactor::Table {
            args: Some(args), ..
        } => {
            let outer = StarScope::with_outer(prefix.clone(), &[]);
            crate::idents::visit_function_args(&args.args, &mut |expr| {
                record_table_expr(sql, expr, ctes, &outer, positions, selects);
            });
            prefix.push_factor(factor, ctes);
        }
        _ => prefix.push_factor(factor, ctes),
    }
}

fn walk_table_exprs(
    sql: &str,
    exprs: &[Expr],
    ctes: &[String],
    outer_scopes: &[StarScope],
    positions: super::super::value::PlaceholderPositions<'_>,
    selects: &mut Vec<SqlSelectFact>,
) {
    for expr in exprs {
        record_table_expr(sql, expr, ctes, outer_scopes, positions, selects);
    }
}

fn record_table_expr(
    sql: &str,
    expr: &Expr,
    ctes: &[String],
    outer_scopes: &[StarScope],
    positions: super::super::value::PlaceholderPositions<'_>,
    selects: &mut Vec<SqlSelectFact>,
) {
    super::super::select::collect_predicate_shapes(expr, selects);
    collect_exists_facts(sql, expr, positions, selects);
    super::super::select::walk_expr_with_outer(
        sql,
        expr,
        ctes,
        false,
        outer_scopes,
        positions,
        selects,
    );
}

/// Record `EXISTS (... UNION ...)` wrappers that sit outside a SELECT.
pub(super) fn collect_exists_facts(
    sql: &str,
    expr: &Expr,
    positions: super::super::value::PlaceholderPositions<'_>,
    selects: &mut Vec<SqlSelectFact>,
) {
    let mut exists_set_operations = Vec::new();
    super::super::exists::collect_exists_at(sql, Some(expr), positions, &mut exists_set_operations);
    if exists_set_operations.is_empty() {
        return;
    }
    selects.push(SqlSelectFact {
        sql_position: (0, 0),
        line: 1,
        tables: Vec::new(),
        predicate_sql: String::new(),
        exists_set_operations,
        relations: Vec::new(),
        in_insert_select: false,
        not_in_subqueries: Vec::new(),
        not_in_columns: Vec::new(),
        count_existence_checks: Vec::new(),
        star_projections: Vec::new(),
        column_uses: Vec::new(),
        catalog_predicates: Vec::new(),
    });
}
