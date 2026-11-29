use super::{
    helpers, lock_clause, simple_select_table, single, PlaceholderPositions, StatementLockCheck,
};
use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{
    BinaryOperator, Expr, Query, SelectItem, SetExpr, Update, UpdateTableFromKind, Visit, Visitor,
};
use std::{collections::BTreeMap, ops::ControlFlow};

pub(super) fn classify(
    update: &Update,
    ctes: &BTreeMap<String, super::LockingCte<'_>>,
    positions: PlaceholderPositions<'_>,
) -> Option<StatementLockCheck> {
    let Some(UpdateTableFromKind::AfterSet(from) | UpdateTableFromKind::BeforeSet(from)) =
        &update.from
    else {
        return None;
    };
    let source = single(from)?;
    let source_access = helpers::access(&source.relation, None, positions);
    if source_access.key_identity_unproven {
        return None;
    }
    let (Some(name), Some(alias), Some(target)) = (
        source_access.relation,
        helpers::qualifier(&source.relation),
        helpers::qualifier(&update.table.relation),
    ) else {
        return None;
    };
    let query = ctes
        .get(&name)
        .filter(|cte| cte.single_reference && lock_clause::replaceable(cte.query, true))?
        .query;
    let locked = simple_select_table(query)?;
    let locked_access = helpers::access(&locked.relation, None, positions);
    let relation = locked_access.relation.as_ref()?;
    let target_access = helpers::access(&update.table.relation, None, positions);
    if locked_access.key_identity_unproven
        || target_access.key_identity_unproven
        || locked_access.relation != target_access.relation
        || locked_access.only != target_access.only
        || !update.table.joins.is_empty()
    {
        return None;
    }
    let Some(Expr::BinaryOp {
        left,
        op: BinaryOperator::Eq,
        right,
    }) = update.selection.as_ref().map(unwrap_expr)
    else {
        return None;
    };
    let join = |left: &Expr, right: &Expr| {
        Some((
            qualified_column(left, &target)?,
            qualified_column(right, &alias)?,
        ))
    };
    let (target_key, cte_key) = join(left, right).or_else(|| join(right, left))?;
    if !super::key_proof::uncorrelated(query, &locked.relation) {
        return None;
    }
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    let qualifier = helpers::qualifier(&locked.relation);
    let mut keys = false;
    let mut prior = Vec::new();
    for item in &select.projection {
        let (expr, output) = match item {
            SelectItem::UnnamedExpr(expr) => (expr, None),
            SelectItem::ExprWithAlias { expr, alias } => (expr, Some(ident_key(alias))),
            _ => return None,
        };
        let input = helpers::column(expr, qualifier.as_deref(), positions)?;
        let output = output.unwrap_or_else(|| input.clone());
        if output == cte_key {
            keys = input == target_key;
        } else if input != target_key {
            prior.push(output);
        }
    }
    if !keys {
        return None;
    }
    if prior.is_empty() {
        return (select.projection.len() == 1
            && query.order_by.is_none()
            && lock_clause::replaceable(query, false))
        .then(|| super::key_proof::redundancy(query, relation, target_key));
    }
    (update
        .assignments
        .visit(&mut Referenced {
            alias: &alias,
            columns: &prior,
            allow_unqualified: true,
            query_depth: 0,
        })
        .is_continue()
        && update.returning.as_ref().is_some_and(|returning| {
            returning
                .visit(&mut Referenced {
                    alias: &alias,
                    columns: &prior,
                    allow_unqualified: false,
                    query_depth: 0,
                })
                .is_break()
        }))
    .then_some(StatementLockCheck::PriorValue {
        relation: locked_access.relation?,
        requires_non_null: !super::key_proof::explicit_non_null(query, &target_key),
        column: target_key,
        only: locked_access.only,
    })
}

fn qualified_column(expr: &Expr, alias: &str) -> Option<String> {
    let Expr::CompoundIdentifier(parts) = unwrap_expr(expr) else {
        return None;
    };
    let [qualifier, column] = parts.as_slice() else {
        return None;
    };
    (ident_key(qualifier) == alias).then(|| ident_key(column))
}

struct Referenced<'a> {
    alias: &'a str,
    columns: &'a [String],
    allow_unqualified: bool,
    query_depth: usize,
}

impl Visitor for Referenced<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.query_depth += 1;
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.query_depth -= 1;
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        if !self.allow_unqualified && self.query_depth != 0 {
            return ControlFlow::Continue(());
        }
        let column = match unwrap_expr(expr) {
            Expr::Identifier(column) if self.allow_unqualified => {
                let name = ident_key(column);
                if name == self.alias {
                    return ControlFlow::Break(());
                }
                Some(name)
            }
            _ => qualified_column(expr, self.alias),
        };
        if column.is_some_and(|column| self.columns.contains(&column)) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }
}
