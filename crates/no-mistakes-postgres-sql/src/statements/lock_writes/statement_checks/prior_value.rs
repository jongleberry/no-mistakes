use super::{
    helpers, lock_clause, simple_select_table, single, PlaceholderPositions, StatementLockCheck,
};
use crate::idents::{ident_key, unwrap_expr};
use crate::lock_inventory::tokens::RowLockMode;
use sqlparser::ast::{BinaryOperator, Expr, SelectItem, SetExpr, Update, UpdateTableFromKind};
use std::collections::BTreeMap;

mod order;
mod returning;

pub(super) fn classify(
    update: &Update,
    ctes: &BTreeMap<String, super::VisibleCte<'_>>,
    positions: PlaceholderPositions<'_>,
    modes: &super::RowModes<'_>,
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
    let modes = modes(query);
    if !lock_clause::replaceable(query, false)
        && !modes
            .as_ref()
            .is_some_and(|modes| !modes.is_empty() && !modes.contains(&RowLockMode::Update))
    {
        return None;
    }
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
            target_column(left, &update.table.relation, &target)?,
            qualified_column(right, &alias)?,
        ))
    };
    let (target_key, cte_key) = join(left, right).or_else(|| join(right, left))?;
    if !super::key_proof::uncorrelated(query, &locked.relation, Some(&target)) {
        return None;
    }
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    let qualifier = helpers::qualifier(&locked.relation);
    let (prior, exposed) = prior_outputs(
        &select.projection,
        qualifier.as_deref(),
        &target_key,
        &cte_key,
        positions,
    )?;
    if prior.is_empty() {
        return (select.projection.len() == 1
            && query.order_by.is_none()
            && !lock_clause::bounds_rows(query)
            && !returning::reads_source(update, &alias, &exposed))
        .then(|| super::key_proof::redundancy(query, relation, target_key, locked_access.only));
    }
    if !modes.is_some_and(|modes| {
        modes
            .iter()
            .any(|mode| matches!(mode, RowLockMode::Share | RowLockMode::NoKeyUpdate))
    }) || !lock_clause::retains_first_row(query.limit_clause.as_ref())
        || order::uses_prior(
            query,
            &select.projection,
            qualifier.as_deref(),
            &target_key,
            positions,
        )
    {
        return None;
    }
    let unqualified_outputs =
        returning::prior_reads(update, &alias, &target_key, &prior, &exposed)?;
    Some(StatementLockCheck::PriorValue {
        relation: relation.to_owned(),
        requires_non_null: !super::key_proof::explicit_non_null(query, &target_key),
        column: target_key,
        only: locked_access.only,
        unqualified_outputs,
    })
}

fn prior_outputs(
    projection: &[SelectItem],
    qualifier: Option<&str>,
    key: &str,
    projected_key: &str,
    positions: PlaceholderPositions<'_>,
) -> Option<(Vec<String>, Vec<String>)> {
    let mut keys = false;
    let mut prior = Vec::new();
    let mut exposed = Vec::new();
    for item in projection {
        let (expr, output) = match item {
            SelectItem::UnnamedExpr(expr) => (expr, None),
            SelectItem::ExprWithAlias { expr, alias } => (expr, Some(ident_key(alias))),
            _ => return None,
        };
        let input = helpers::column(expr, qualifier, positions)?;
        let output = output.unwrap_or_else(|| input.clone());
        if exposed.contains(&output) {
            return None;
        }
        exposed.push(output.clone());
        if output == projected_key {
            keys = input == key;
        } else if input != key {
            prior.push(output);
        }
    }
    if !keys {
        return None;
    }
    Some((prior, exposed))
}

fn target_column(expr: &Expr, table: &sqlparser::ast::TableFactor, alias: &str) -> Option<String> {
    if let Some(col) = qualified_column(expr, alias) {
        return Some(col);
    }
    let sqlparser::ast::TableFactor::Table {
        name, alias: None, ..
    } = table
    else {
        return None;
    };
    let Expr::CompoundIdentifier(parts) = unwrap_expr(expr) else {
        return None;
    };
    let ([schema, rel, column], [s_part, r_part]) = (parts.as_slice(), name.0.as_slice()) else {
        return None;
    };
    (s_part
        .as_ident()
        .is_some_and(|s| ident_key(s) == ident_key(schema))
        && r_part
            .as_ident()
            .is_some_and(|r| ident_key(r) == ident_key(rel)))
    .then(|| ident_key(column))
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
