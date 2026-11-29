use crate::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{Assignment, AssignmentTarget, Expr, Ident, ObjectName, TableFactor, Update};

pub(super) fn all(update: &Update) -> bool {
    if update.from.is_some() || !update.table.joins.is_empty() || update.assignments.is_empty() {
        return false;
    }
    let TableFactor::Table { name, alias, .. } = &update.table.relation else {
        return false;
    };
    let alias = alias.as_ref().map(|alias| &alias.name);
    update
        .assignments
        .iter()
        .all(|assignment| matches_assignment(assignment, name, alias))
}

fn matches_assignment(assignment: &Assignment, table: &ObjectName, alias: Option<&Ident>) -> bool {
    match (&assignment.target, unwrap_expr(&assignment.value)) {
        (AssignmentTarget::ColumnName(target), value) => same_column(target, value, table, alias),
        (AssignmentTarget::Tuple(targets), Expr::Tuple(values)) => {
            !targets.is_empty()
                && targets.len() == values.len()
                && targets
                    .iter()
                    .zip(values)
                    .all(|(target, value)| same_column(target, value, table, alias))
        }
        _ => false,
    }
}

fn same_column(
    target: &ObjectName,
    value: &Expr,
    table: &ObjectName,
    alias: Option<&Ident>,
) -> bool {
    let [target] = target.0.as_slice() else {
        return false;
    };
    let Some(target) = target.as_ident() else {
        return false;
    };
    match unwrap_expr(value) {
        Expr::Identifier(column) => ident_key(target) == ident_key(column),
        Expr::CompoundIdentifier(parts) => parts.split_last().is_some_and(|(column, qualifier)| {
            ident_key(target) == ident_key(column) && matches_qualifier(qualifier, table, alias)
        }),
        _ => false,
    }
}

fn matches_qualifier(qualifier: &[Ident], table: &ObjectName, alias: Option<&Ident>) -> bool {
    if let Some(alias) = alias {
        return matches!(qualifier, [name] if ident_key(name) == ident_key(alias));
    }
    if let [name] = qualifier {
        return table
            .0
            .last()
            .and_then(|part| part.as_ident())
            .is_some_and(|last| ident_key(last) == ident_key(name));
    }
    !qualifier.is_empty()
        && qualifier.len() == table.0.len()
        && qualifier.iter().zip(&table.0).all(|(name, part)| {
            part.as_ident()
                .is_some_and(|part| ident_key(part) == ident_key(name))
        })
}
