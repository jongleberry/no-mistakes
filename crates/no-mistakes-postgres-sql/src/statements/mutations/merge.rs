use super::super::select::StarScope;
use super::SqlSelectFact;
use sqlparser::ast::{Merge, MergeAction, MergeClauseKind, MergeInsertKind, MergeUpdateKind};

/// MERGE predicates and action subqueries share the existing shape/query walk.
pub(super) fn collect(
    sql: &str,
    statement: &Merge,
    ctes: &[String],
    selects: &mut Vec<SqlSelectFact>,
    positions: super::super::value::PlaceholderPositions<'_>,
) {
    let mut table_prefix = StarScope::default();
    super::walk_factor(
        sql,
        &statement.table,
        ctes,
        &mut table_prefix,
        selects,
        positions,
    );
    let mut source_prefix = StarScope::default();
    super::walk_factor(
        sql,
        &statement.source,
        ctes,
        &mut source_prefix,
        selects,
        positions,
    );
    let mut merge_scope = table_prefix.clone();
    merge_scope.push_factor(&statement.source, ctes);
    let merge_outer = StarScope::with_outer(merge_scope, &[]);
    let target_outer = StarScope::with_outer(table_prefix, &[]);
    let source_outer = StarScope::with_outer(source_prefix, &[]);
    super::walk_side_queries(
        sql,
        (&[], &[]),
        Some(&statement.on),
        ctes,
        &merge_outer,
        selects,
        positions,
    );
    for clause in &statement.clauses {
        let clause_outer = match clause.clause_kind {
            MergeClauseKind::Matched => &merge_outer,
            MergeClauseKind::NotMatched | MergeClauseKind::NotMatchedByTarget => &source_outer,
            MergeClauseKind::NotMatchedBySource => &target_outer,
        };
        super::walk_side_queries(
            sql,
            (&[], &[]),
            clause.predicate.as_ref(),
            ctes,
            clause_outer,
            selects,
            positions,
        );
        collect_action_shapes(sql, &clause.action, positions, selects);
        super::super::select::walk_node_with_outer(
            sql,
            &clause.action,
            ctes,
            false,
            clause_outer,
            positions,
            selects,
        );
    }
}

fn collect_action_shapes(
    sql: &str,
    action: &MergeAction,
    positions: super::super::value::PlaceholderPositions<'_>,
    selects: &mut Vec<SqlSelectFact>,
) {
    match action {
        MergeAction::Update(update) => {
            if let MergeUpdateKind::Set(assignments) = &update.kind {
                for assignment in assignments {
                    action_expr(sql, &assignment.value, positions, selects);
                }
            }
        }
        MergeAction::Insert(insert) => {
            if let MergeInsertKind::Values(values) = &insert.kind {
                for row in &values.rows {
                    for expr in &row.content {
                        action_expr(sql, expr, positions, selects);
                    }
                }
            }
        }
        MergeAction::Delete { .. } | MergeAction::DoNothing { .. } => {}
    }
}

fn action_expr(
    sql: &str,
    expr: &sqlparser::ast::Expr,
    positions: super::super::value::PlaceholderPositions<'_>,
    selects: &mut Vec<SqlSelectFact>,
) {
    super::super::select::collect_predicate_shapes(expr, selects);
    super::factor::collect_exists_facts(sql, expr, positions, selects);
}
