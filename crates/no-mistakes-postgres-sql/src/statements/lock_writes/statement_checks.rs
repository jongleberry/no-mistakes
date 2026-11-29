use super::{cte_delete, helpers, PlaceholderPositions};
use crate::idents::unwrap_expr;
use sqlparser::ast::{
    BinaryOperator, Expr, FromTable, InTarget, LimitClause, NonBlock, Query, SelectItem, SetExpr,
    Statement, TableWithJoins,
};
use std::collections::BTreeMap;
mod membership;
mod prior_value;
mod relation_references;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatementLockCheck {
    RedundantSubquery,
    PriorValue,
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
    let ctes = relation_references::locking_ctes(query);
    if ctes.values().any(|query| replaceable_lock(query))
        && cte_delete::linked(statement, positions) == Some(cte_delete::CteWriteLink::Complete)
    {
        out.push(StatementLockCheck::RedundantSubquery);
    }
    for cte in query
        .with
        .iter()
        .flat_map(|with| &with.cte_tables)
        .map(|cte| cte.query.as_ref())
        .chain(std::iter::once(query.as_ref()))
    {
        match cte.body.as_ref() {
            SetExpr::Update(stmt) | SetExpr::Delete(stmt) => {
                check_write(stmt, &ctes, positions, out)
            }
            _ => {}
        }
    }
}

fn check_write(
    statement: &Statement,
    ctes: &BTreeMap<String, &Query>,
    positions: PlaceholderPositions<'_>,
    out: &mut Vec<StatementLockCheck>,
) {
    let (target, predicate) = match statement {
        Statement::Update(update) => {
            if let Some(check) = prior_value::classify(update, ctes, positions) {
                out.push(check);
            }
            (Some(&update.table), update.selection.as_ref())
        }
        Statement::Delete(delete) => {
            let (FromTable::WithFromKeyword(from) | FromTable::WithoutKeyword(from)) = &delete.from;
            (single(from), delete.selection.as_ref())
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
                    membership::check_guard(predicate, out);
                    continue;
                };
                (
                    query,
                    helpers::column(left, qualifier.as_deref(), positions),
                )
            }
            _ => {
                membership::check_guard(predicate, out);
                continue;
            }
        };
        let cte = cte_projection(query, ctes, positions);
        let locked = cte.unwrap_or(query);
        if !membership::contains_lock(locked) {
            continue;
        }
        let same_relation = simple_select_table(locked).is_some_and(|table| {
            let locked_access = helpers::access(&table.relation, None, positions);
            target_access.relation.is_some()
                && !target_access.key_identity_unproven
                && !locked_access.key_identity_unproven
                && locked_access.relation == target_access.relation
                && locked_access.only == target_access.only
        });
        let only_key = replaceable_lock(locked)
            && cte.is_none_or(|_| membership::unrestricted_projection(query))
            && key.as_deref().is_some_and(|key| {
                projects_only(locked, key, positions) && projects_only(query, key, positions)
            });
        out.push(
            if std::ptr::eq(write_predicate, predicate) && same_relation && only_key {
                StatementLockCheck::RedundantSubquery
            } else {
                StatementLockCheck::Guard
            },
        );
    }
}

pub(super) fn blocking_lock(query: &Query) -> bool {
    !query.locks.is_empty()
        && query
            .locks
            .iter()
            .all(|lock| !matches!(lock.nonblock, Some(NonBlock::SkipLocked)))
}

fn replaceable_lock(query: &Query) -> bool {
    !query.locks.is_empty()
        && query.locks.iter().all(|lock| lock.nonblock.is_none())
        && query.fetch.is_none()
        && query.limit_clause.as_ref().is_none_or(|limit| {
            matches!(limit, LimitClause::LimitOffset { offset: None, limit_by, .. } if limit_by.is_empty())
        })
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
    ctes: &BTreeMap<String, &'a Query>,
    positions: PlaceholderPositions<'_>,
) -> Option<&'a Query> {
    if query.with.is_some() || !query.locks.is_empty() {
        return None;
    }
    let table = simple_select_table(query)?;
    let relation = helpers::access(&table.relation, None, positions).relation?;
    ctes.get(&relation).copied()
}
