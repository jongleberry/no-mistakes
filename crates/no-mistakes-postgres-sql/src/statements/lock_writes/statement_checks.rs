use super::{cte_delete, helpers, PlaceholderPositions};
use crate::idents::unwrap_expr;
use crate::statements::limit::is_zero_limited;
use cte_scope::VisibleCte;
use sqlparser::ast::{
    BinaryOperator, Expr, FromTable, InTarget, Query, SetExpr, Statement, TableFactor,
    TableWithJoins,
};
use std::collections::BTreeMap;
mod cte_scope;
mod key_proof;
mod lock_clause;
mod membership;
pub(crate) use membership::{
    collect_discarded_exists_queries, collect_discarded_exists_with_calls,
};
mod prior_value;
mod relation_references;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatementLockCheck {
    RedundantSubquery {
        relation: String,
        column: String,
        only: bool,
        requires_non_null: bool,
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
    modes: &RowModes<'_>,
    out: &mut Vec<StatementLockCheck>,
) {
    let Statement::Query(query) = statement else {
        check_write(statement, &BTreeMap::new(), positions, modes, false, out);
        return;
    };
    cte_scope::check_query(query, &BTreeMap::new(), positions, modes, out);
}

type RowModes<'a> = dyn Fn(&Query) -> Option<Vec<crate::lock_inventory::tokens::RowLockMode>> + 'a;

fn check_write(
    statement: &Statement,
    ctes: &BTreeMap<String, VisibleCte<'_>>,
    positions: PlaceholderPositions<'_>,
    modes: &RowModes<'_>,
    linked_delete: bool,
    out: &mut Vec<StatementLockCheck>,
) {
    let (target, predicate, is_delete, has_extra_sources) = match statement {
        Statement::Update(update) => {
            let prior = prior_value::classify(update, ctes, positions, modes);
            membership::check_update_joins(update, ctes, prior.is_some(), out);
            out.extend(prior);
            (
                Some(&update.table),
                update.selection.as_ref(),
                false,
                update.from.is_some(),
            )
        }
        Statement::Delete(delete) => {
            membership::check_delete_joins(delete, ctes, linked_delete, out);
            let (FromTable::WithFromKeyword(from) | FromTable::WithoutKeyword(from)) = &delete.from;
            (
                single(from),
                delete.selection.as_ref(),
                true,
                delete.using.is_some(),
            )
        }
        Statement::Merge(merge) => return membership::check_merge(merge, ctes, out),
        _ => return membership::check_upsert(statement, ctes, out),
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
            Expr::Exists { .. } => {
                membership::check_guard(predicate, ctes, out);
                continue;
            }
            Expr::In {
                expr,
                target: InTarget::Subquery(subquery),
                negated,
                ..
            } => (
                subquery.as_ref(),
                (!negated)
                    .then(|| key_proof::local_column(expr, &target.relation, positions))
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
                    key_proof::local_column(left, &target.relation, positions),
                )
            }
            _ => {
                membership::check_guard(predicate, ctes, out);
                continue;
            }
        };
        let cte = key_proof::cte_projection(query, ctes, positions);
        let locked = cte.map_or(query, |cte| cte.query);
        if is_zero_limited(query)
            || !cte.map_or_else(
                || membership::contains_guard(query, ctes),
                |cte| cte.has_guard,
            )
        {
            membership::check_guard(predicate, ctes, out);
            continue;
        }
        let same_relation = simple_select_table(locked).is_some_and(|table| {
            let locked_access = helpers::access(&table.relation, None, positions);
            key_proof::uncorrelated(locked, &table.relation, qualifier.as_deref())
                && !target_access.key_identity_unproven
                && !locked_access.key_identity_unproven
                && locked_access.relation.as_ref().is_some_and(|name| {
                    target_access.relation.as_ref() == Some(name) && !ctes.contains_key(name)
                })
                && locked_access.only == target_access.only
        });
        let same_keys = !has_extra_sources
            && std::ptr::eq(write_predicate, predicate)
            && same_relation
            && cte.is_none_or(|cte| {
                cte.single_reference && membership::unrestricted_projection(query, positions)
            })
            && key.as_deref().is_some_and(|key| {
                key_proof::projected_key(locked, key, positions).is_some_and(|projected| {
                    cte.is_none()
                        || key_proof::projected_key(query, &projected, positions).is_some()
                })
            });
        if same_keys && locked.order_by.is_some() && lock_clause::replaceable(locked, true) {
            continue;
        }
        let check = target_access.relation.as_ref().zip(key).filter(|_| {
            same_keys
                && lock_clause::replaceable(locked, is_delete)
                && !lock_clause::bounds_rows(locked)
        });
        out.push(check.map_or(StatementLockCheck::Guard, |(relation, key)| {
            key_proof::redundancy(locked, relation, key, target_access.only)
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
    single(&select.from).filter(|table| {
        !matches!(
            table.relation,
            TableFactor::Table {
                sample: Some(_),
                ..
            }
        )
    })
}
