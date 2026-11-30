use super::{cte_delete, helpers, PlaceholderPositions};
use crate::idents::unwrap_expr;
use cte_scope::VisibleCte;
use sqlparser::ast::{
    BinaryOperator, Expr, FromTable, InTarget, Query, SelectItem, SetExpr, Statement,
    TableWithJoins,
};
use std::collections::BTreeMap;
mod cte_scope;
mod key_proof;
mod lock_clause;
mod membership;
mod prior_value;
mod relation_references;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatementLockCheck {
    RedundantSubquery {
        relation: String,
        non_null_column: Option<String>,
    },
    PriorValue {
        relation: String,
        column: String,
        only: bool,
        requires_non_null: bool,
        unqualified_outputs: Vec<String>,
    },
    Guard,
}

pub(super) fn collect(
    statement: &Statement,
    positions: PlaceholderPositions<'_>,
    out: &mut Vec<StatementLockCheck>,
) {
    let Statement::Query(query) = statement else {
        check_write(statement, &BTreeMap::new(), positions, out);
        return;
    };
    if let Some(check) = cte_delete::linked(statement, positions) {
        if let Some(locked) = relation_references::replaceable_cte(query) {
            if let Some(relation) = simple_select_table(locked)
                .and_then(|table| helpers::access(&table.relation, None, positions).relation)
            {
                let non_null_column = match check {
                    cte_delete::CteWriteLink::Complete => None,
                    cte_delete::CteWriteLink::RequiresNonNull(column) => Some(column),
                };
                out.push(StatementLockCheck::RedundantSubquery {
                    relation,
                    non_null_column,
                });
            }
        }
    }
    cte_scope::check_query(query, &BTreeMap::new(), positions, out);
}

fn check_write(
    statement: &Statement,
    ctes: &BTreeMap<String, VisibleCte<'_>>,
    positions: PlaceholderPositions<'_>,
    out: &mut Vec<StatementLockCheck>,
) {
    let (target, predicate, is_delete) = match statement {
        Statement::Update(update) => {
            if let Some(check) = prior_value::classify(update, ctes, positions) {
                out.push(check);
            }
            (Some(&update.table), update.selection.as_ref(), false)
        }
        Statement::Delete(delete) => {
            let (FromTable::WithFromKeyword(from) | FromTable::WithoutKeyword(from)) = &delete.from;
            (single(from), delete.selection.as_ref(), true)
        }
        _ => return,
    };
    let (Some(target), Some(predicate)) = (target.filter(|t| t.joins.is_empty()), predicate) else {
        return;
    };
    let target_access = helpers::access(&target.relation, None, positions);
    let qualifier = helpers::qualifier(&target.relation);
    let mut conjuncts = Vec::new();
    membership::predicates_of(predicate, &mut conjuncts);
    let write_predicate = unwrap_expr(predicate);
    for predicate in conjuncts {
        let (query, key) = match predicate {
            Expr::Exists { subquery, .. } => (subquery.as_ref(), None),
            Expr::In {
                expr,
                target: InTarget::Subquery(subquery),
                negated,
                ..
            } => (
                subquery.as_ref(),
                (!negated)
                    .then(|| helpers::column(expr, qualifier.as_deref(), positions))
                    .flatten(),
            ),
            Expr::AnyOp {
                left,
                compare_op: BinaryOperator::Eq,
                right,
                ..
            } => {
                let Some(query) = membership::membership_query(right) else {
                    membership::check_guard(predicate, ctes, out);
                    continue;
                };
                (
                    query,
                    helpers::column(left, qualifier.as_deref(), positions),
                )
            }
            _ => {
                membership::check_guard(predicate, ctes, out);
                continue;
            }
        };
        let cte = cte_projection(query, ctes, positions);
        let locked = cte.map_or(query, |cte| cte.query);
        if !cte.map_or_else(
            || membership::contains_guard(query, ctes),
            |cte| cte.has_guard,
        ) {
            membership::check_guard(predicate, ctes, out);
            continue;
        }
        let same_relation = simple_select_table(locked).is_some_and(|table| {
            let locked_access = helpers::access(&table.relation, None, positions);
            key_proof::uncorrelated(locked, &table.relation)
                && target_access.relation.is_some()
                && !target_access.key_identity_unproven
                && !locked_access.key_identity_unproven
                && locked_access.relation == target_access.relation
                && locked_access.only == target_access.only
        });
        let same_keys = std::ptr::eq(write_predicate, predicate)
            && same_relation
            && cte.is_none_or(|cte| {
                cte.single_reference && membership::unrestricted_projection(query, positions)
            })
            && key.as_deref().is_some_and(|key| {
                projects_only(locked, key, positions) && projects_only(query, key, positions)
            });
        if same_keys && locked.order_by.is_some() && lock_clause::replaceable(locked, true) {
            continue;
        }
        let check = target_access
            .relation
            .as_ref()
            .zip(key)
            .filter(|_| same_keys && lock_clause::replaceable(locked, is_delete));
        out.push(check.map_or(StatementLockCheck::Guard, |(relation, key)| {
            key_proof::redundancy(locked, relation, key)
        }));
    }
}

fn single(tables: &[TableWithJoins]) -> Option<&TableWithJoins> {
    let [table] = tables else { return None };
    table.joins.is_empty().then_some(table)
}

fn simple_select_table(query: &Query) -> Option<&TableWithJoins> {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    single(&select.from)
}

fn select_projection(query: &Query) -> Option<&[SelectItem]> {
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    Some(&select.projection)
}

fn projects_only(query: &Query, key: &str, positions: PlaceholderPositions<'_>) -> bool {
    let Some([SelectItem::UnnamedExpr(expr)]) = select_projection(query) else {
        return false;
    };
    let qualifier =
        simple_select_table(query).and_then(|table| helpers::qualifier(&table.relation));
    helpers::column(expr, qualifier.as_deref(), positions).as_deref() == Some(key)
}

fn cte_projection<'a>(
    query: &Query,
    ctes: &BTreeMap<String, VisibleCte<'a>>,
    positions: PlaceholderPositions<'_>,
) -> Option<VisibleCte<'a>> {
    if query.with.is_some() || !query.locks.is_empty() {
        return None;
    }
    let table = simple_select_table(query)?;
    let relation = helpers::access(&table.relation, None, positions).relation?;
    ctes.get(&relation).copied()
}
