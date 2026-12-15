use super::super::super::predicates::Projection;
use super::super::super::SqlSelectFact;
use super::super::projection::Policy;
use super::super::stars::StarScope;
use super::super::WalkScope;
use super::walk_expr_projected;
use sqlparser::ast::{TableFactor, TableWithJoins};

pub(super) fn walk_from_joins(
    from: &[TableWithJoins],
    scope: WalkScope<'_>,
    policy: Policy<'_, impl Projection>,
    out: &mut Vec<SqlSelectFact>,
) {
    for table in from {
        let mut join_scope = StarScope::default();
        walk_factor(&table.relation, scope, &mut join_scope, policy, out);
        for join in &table.joins {
            walk_factor(&join.relation, scope, &mut join_scope, policy, out);
            if let Some(expr) = super::super::join_expr(&join.join_operator) {
                let join_outer = StarScope::with_outer(join_scope.clone(), scope.outer_scopes);
                walk_expr_projected(expr, scope.with_outer(&join_outer), policy, out);
            }
        }
    }
}

fn walk_factor(
    factor: &TableFactor,
    scope: WalkScope<'_>,
    join_scope: &mut StarScope,
    policy: Policy<'_, impl Projection>,
    out: &mut Vec<SqlSelectFact>,
) {
    if let TableFactor::NestedJoin {
        table_with_joins, ..
    } = factor
    {
        walk_from_joins(std::slice::from_ref(table_with_joins), scope, policy, out);
    }
    join_scope.push_factor(factor, scope.ctes);
}
