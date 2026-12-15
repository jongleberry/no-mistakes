use super::super::select::StarScope;
use super::{walk_factor, SqlRelationPredicateFact, SqlSelectFact};
use sqlparser::ast::{Expr, FromTable, Join, TableWithJoins, UpdateTableFromKind};

pub(in crate::statements::mutations) fn from_tables(
    from: &UpdateTableFromKind,
) -> &[TableWithJoins] {
    match from {
        UpdateTableFromKind::BeforeSet(tables) | UpdateTableFromKind::AfterSet(tables) => tables,
    }
}

pub(in crate::statements::mutations) fn delete_tables(from: &FromTable) -> Vec<TableWithJoins> {
    match from {
        FromTable::WithFromKeyword(tables) | FromTable::WithoutKeyword(tables) => tables.clone(),
    }
}

pub(in crate::statements::mutations) fn push_group(
    sql: &str,
    tables: &[TableWithJoins],
    selection: Option<&Expr>,
    ctes: &[String],
    positions: super::super::value::PlaceholderPositions<'_>,
    out: &mut Vec<Vec<SqlRelationPredicateFact>>,
) {
    let relations =
        super::super::predicates::write_relations(sql, tables, selection, ctes, positions);
    if !relations.is_empty() {
        out.push(relations);
    }
}

pub(in crate::statements::mutations) fn walk_side_queries(
    sql: &str,
    (peer_tables, target_joins): (&[TableWithJoins], &[Join]),
    selection: Option<&Expr>,
    ctes: &[String],
    selection_outer: &[StarScope],
    selects: &mut Vec<SqlSelectFact>,
    positions: super::super::value::PlaceholderPositions<'_>,
) {
    if let Some(selection) = selection {
        super::super::select::collect_predicate_shapes(selection, selects);
        super::factor::collect_exists_facts(sql, selection, positions, selects);
        super::super::select::walk_expr_with_outer(
            sql,
            selection,
            ctes,
            false,
            selection_outer,
            positions,
            selects,
        );
    }
    let mut target_prefix = StarScope::default();
    walk_joins(
        sql,
        target_joins,
        ctes,
        &mut target_prefix,
        selects,
        positions,
    );
    let mut prefix = StarScope::default();
    walk_peer_tables(sql, peer_tables, ctes, &mut prefix, selects, positions);
}

pub(in crate::statements::mutations) fn walk_peer_tables(
    sql: &str,
    tables: &[TableWithJoins],
    ctes: &[String],
    prefix: &mut StarScope,
    selects: &mut Vec<SqlSelectFact>,
    positions: super::super::value::PlaceholderPositions<'_>,
) {
    for table in tables {
        walk_factor(sql, &table.relation, ctes, prefix, selects, positions);
        walk_joins(sql, &table.joins, ctes, prefix, selects, positions);
    }
}

fn walk_joins(
    sql: &str,
    joins: &[Join],
    ctes: &[String],
    prefix: &mut StarScope,
    selects: &mut Vec<SqlSelectFact>,
    positions: super::super::value::PlaceholderPositions<'_>,
) {
    for join in joins {
        walk_factor(sql, &join.relation, ctes, prefix, selects, positions);
        if let Some(expr) = super::super::select::join_expr(&join.join_operator) {
            super::super::select::collect_predicate_shapes(expr, selects);
            super::factor::collect_exists_facts(sql, expr, positions, selects);
            let join_outer = StarScope::with_outer(prefix.clone(), &[]);
            super::super::select::walk_expr_with_outer(
                sql,
                expr,
                ctes,
                false,
                &join_outer,
                positions,
                selects,
            );
        }
    }
}
