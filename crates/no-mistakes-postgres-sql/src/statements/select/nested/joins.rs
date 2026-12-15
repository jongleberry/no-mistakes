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
    prefix: &mut StarScope,
    policy: Policy<'_, impl Projection>,
    out: &mut Vec<SqlSelectFact>,
) {
    for table in from {
        walk_factor(&table.relation, scope, prefix, policy, out);
        for join in &table.joins {
            walk_factor(&join.relation, scope, prefix, policy, out);
            if let Some(expr) = super::super::join_expr(&join.join_operator) {
                let join_outer = StarScope::with_outer(prefix.clone(), scope.outer_scopes);
                walk_expr_projected(expr, scope.with_outer(&join_outer), policy, out);
            }
        }
    }
}

fn walk_factor(
    factor: &TableFactor,
    scope: WalkScope<'_>,
    prefix: &mut StarScope,
    policy: Policy<'_, impl Projection>,
    out: &mut Vec<SqlSelectFact>,
) {
    if let TableFactor::NestedJoin {
        table_with_joins,
        alias,
    } = factor
    {
        let before = prefix.snapshot();
        walk_from_joins(
            std::slice::from_ref(table_with_joins),
            scope,
            prefix,
            policy,
            out,
        );
        if let Some(alias) = alias {
            prefix.apply_join_alias(before, alias);
        }
    } else {
        prefix.push_factor(factor, scope.ctes);
    }
}
