use super::super::predicates::Projection;
use super::super::SqlSelectFact;
use super::projection::Policy;
use super::stars::StarScope;
use super::WalkScope;
use crate::star_projection::WholeRowUses;
use sqlparser::ast::{Expr, JoinConstraint, Select, TableFactor, TableWithJoins};

pub(super) fn table_names(from: &[TableWithJoins], ctes: &[String]) -> Vec<String> {
    let mut names = Vec::new();
    for table in from {
        push_table(&table.relation, ctes, &mut names);
        for join in &table.joins {
            push_table(&join.relation, ctes, &mut names);
        }
    }
    names
}

pub(super) fn collect_derived_queries(
    from: &[TableWithJoins],
    scope: WalkScope<'_>,
    policy: Policy<'_, impl Projection>,
    whole_rows: Option<&WholeRowUses>,
    out: &mut Vec<SqlSelectFact>,
) {
    let mut prefix = StarScope::default();
    collect_derived_with_prefix(from, scope, &mut prefix, policy, whole_rows, out);
}

fn collect_derived_with_prefix(
    from: &[TableWithJoins],
    scope: WalkScope<'_>,
    prefix: &mut StarScope,
    policy: Policy<'_, impl Projection>,
    whole_rows: Option<&WholeRowUses>,
    out: &mut Vec<SqlSelectFact>,
) {
    for factor in from.iter().flat_map(|table| {
        std::iter::once(&table.relation).chain(table.joins.iter().map(|join| &join.relation))
    }) {
        collect_derived_factor(factor, scope, prefix, policy, whole_rows, out);
    }
}

fn collect_derived_factor(
    table: &TableFactor,
    scope: WalkScope<'_>,
    prefix: &mut StarScope,
    policy: Policy<'_, impl Projection>,
    whole_rows: Option<&WholeRowUses>,
    out: &mut Vec<SqlSelectFact>,
) {
    match table {
        TableFactor::Derived {
            lateral, subquery, ..
        } => {
            let derived_outer;
            let sub_scope = if *lateral && !prefix.is_empty() {
                derived_outer = StarScope::with_outer(prefix.clone(), scope.outer_scopes);
                scope.with_outer(&derived_outer)
            } else {
                scope
            };
            let start = out.len();
            let narrowed = whole_rows.is_some_and(|uses| uses.narrows_derived(table));
            super::collector::collect_query_projected_with_outer(
                subquery,
                sub_scope,
                false,
                policy.with_narrowed(narrowed),
                out,
            );
            if let TableFactor::Derived {
                alias: Some(alias), ..
            } = table
            {
                let name = crate::idents::ident_key(&alias.name);
                if whole_rows.is_some_and(|uses| uses.column_candidate(table, &name)) {
                    super::collector::mark_conditional(subquery, &mut out[start..], vec![name]);
                }
            }
            prefix.push_factor(table, scope.ctes);
        }
        TableFactor::NestedJoin {
            table_with_joins,
            alias,
        } => {
            let before = prefix.snapshot();
            collect_derived_with_prefix(
                std::slice::from_ref(table_with_joins),
                scope,
                prefix,
                policy,
                whole_rows.filter(|_| alias.is_none()),
                out,
            );
            if let Some(alias) = alias {
                prefix.apply_join_alias(before, alias);
            }
        }
        _ => prefix.push_factor(table, scope.ctes),
    }
}

fn push_table(table: &TableFactor, ctes: &[String], names: &mut Vec<String>) {
    match table {
        TableFactor::Table { name, .. } => {
            if let Some(table) = super::super::predicates::base_table(name, ctes) {
                names.push(table);
            }
        }
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => names.extend(table_names(std::slice::from_ref(table_with_joins), ctes)),
        _ => {}
    }
}

pub(in crate::statements) fn predicate_text(select: &Select) -> String {
    where_and_join_text(select.selection.as_ref(), &select.from)
}

/// The WHERE condition and every JOIN ON condition of one statement, as SQL.
pub(in crate::statements) fn where_and_join_text(
    selection: Option<&Expr>,
    from: &[TableWithJoins],
) -> String {
    let mut parts = Vec::new();
    if let Some(selection) = selection {
        parts.push(selection.to_string());
    }
    for table in from {
        for join in &table.joins {
            if let Some(expr) = join_expr(&join.join_operator) {
                parts.push(expr.to_string());
            }
        }
    }
    parts.join(" ")
}

pub(super) fn join_expr(operator: &sqlparser::ast::JoinOperator) -> Option<&Expr> {
    match operator {
        sqlparser::ast::JoinOperator::Join(JoinConstraint::On(expr))
        | sqlparser::ast::JoinOperator::Inner(JoinConstraint::On(expr))
        | sqlparser::ast::JoinOperator::Left(JoinConstraint::On(expr))
        | sqlparser::ast::JoinOperator::LeftOuter(JoinConstraint::On(expr))
        | sqlparser::ast::JoinOperator::Right(JoinConstraint::On(expr))
        | sqlparser::ast::JoinOperator::RightOuter(JoinConstraint::On(expr))
        | sqlparser::ast::JoinOperator::FullOuter(JoinConstraint::On(expr)) => Some(expr),
        _ => None,
    }
}
