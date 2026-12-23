use super::{from_expr_at, PlaceholderPositions};
use crate::idents::{ident_key, object_name_ident};
use crate::statement_facts::{SqlAssignmentFact, SqlSubscriptRead, SqlValueForm};
use sqlparser::ast::{
    Assignment, AssignmentTarget, Expr, FunctionArg, FunctionArgExpr, FunctionArguments,
    ObjectName, ObjectNamePart,
};
use sqlparser::tokenizer::TokenWithSpan;
mod target_part;
use target_part::target_part;
pub(in crate::statements) use target_part::TargetNames;

pub(in crate::statements) fn overwritten_columns(assignment: &Assignment) -> Vec<String> {
    match (&assignment.target, &assignment.value) {
        (AssignmentTarget::ColumnName(column), value) => {
            overwritten_column(column, value).into_iter().collect()
        }
        (AssignmentTarget::Tuple(columns), Expr::Tuple(values))
            if columns.len() == values.len() =>
        {
            columns
                .iter()
                .zip(values)
                .filter_map(|(column, value)| overwritten_column(column, value))
                .collect()
        }
        _ => Vec::new(),
    }
}

fn overwritten_column(column: &sqlparser::ast::ObjectName, value: &Expr) -> Option<String> {
    let [sqlparser::ast::ObjectNamePart::Identifier(target)] = column.0.as_slice() else {
        return None;
    };
    let name = ident_key(target);
    let Expr::CompoundIdentifier(parts) = crate::idents::unwrap_expr(value) else {
        return None;
    };
    let [qualifier, source] = parts.as_slice() else {
        return None;
    };
    (ident_key(qualifier) == "excluded" && ident_key(source) == name).then_some(name)
}

/// The facts of one `SET` list, with each subscript read of a column that the
/// list assigns marked as such.
pub(in crate::statements) fn from_assignments_at(
    assignments: &[Assignment],
    tokens: &[TokenWithSpan],
    positions: PlaceholderPositions<'_>,
    names: &TargetNames,
) -> Vec<SqlAssignmentFact> {
    let set: Vec<String> = assignments
        .iter()
        .flat_map(|assignment| listed(&assignment.target))
        .filter_map(|name| name.0.first().and_then(ObjectNamePart::as_ident))
        .map(ident_key)
        .collect();
    let mut facts: Vec<_> = assignments
        .iter()
        .flat_map(|assignment| from_assignment_at(assignment, tokens, positions, names))
        .collect();
    for read in facts
        .iter_mut()
        .flat_map(|fact| fact.part.iter_mut().flatten())
    {
        if let SqlSubscriptRead::Target { column, assigned } = read {
            *assigned = set.contains(column);
        }
    }
    facts
}

fn listed(target: &AssignmentTarget) -> &[ObjectName] {
    match target {
        AssignmentTarget::ColumnName(name) => std::slice::from_ref(name),
        AssignmentTarget::Tuple(names) => names.as_slice(),
    }
}

/// One fact for each assignment. A `(a, b[…]) = (x, y)` list with a subscript or a
/// field is judged column by column; without one it stays one fact for the whole list.
fn from_assignment_at(
    assignment: &Assignment,
    tokens: &[TokenWithSpan],
    positions: PlaceholderPositions<'_>,
    target: &TargetNames,
) -> Vec<SqlAssignmentFact> {
    let names = listed(&assignment.target);
    let listed = matches!(assignment.target, AssignmentTarget::Tuple(_));
    let parts: Vec<_> = names
        .iter()
        .map(|name| target_part(name.0.first(), tokens, positions, target))
        .collect();
    let split = listed && parts.iter().any(Option::is_some);
    names
        .iter()
        .zip(parts)
        .take(if split { names.len() } else { 1 })
        .enumerate()
        .map(|(index, (name, part))| {
            // PostgreSQL qualifies no SET target, so a dotted name selects a field.
            let column = name
                .0
                .first()
                .and_then(ObjectNamePart::as_ident)
                .map(ident_key)
                .unwrap_or_default();
            let item = split
                .then(|| row_item(&assignment.value, index, names.len()))
                .flatten();
            let mut form = from_expr_at(item.unwrap_or(&assignment.value), positions);
            // Otherwise only a sub-SELECT can fill a column list.
            if split && item.is_none() && form != SqlValueForm::Subquery {
                form = SqlValueForm::Other;
            }
            if part.is_some() {
                form = without_self(form, &column);
            }
            SqlAssignmentFact { column, form, part }
        })
        .collect()
}

/// The element of a `(…)` or `ROW(…)` value that lines up with one listed column.
fn row_item(value: &Expr, index: usize, width: usize) -> Option<&Expr> {
    match crate::idents::unwrap_expr(value) {
        Expr::Tuple(items) if items.len() == width => items.get(index),
        Expr::Function(function) if is_row(&function.name) => {
            let FunctionArguments::List(list) = &function.args else {
                return None;
            };
            match list.args.get(index) {
                Some(FunctionArg::Unnamed(FunctionArgExpr::Expr(item)))
                    if list.args.len() == width =>
                {
                    Some(item)
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn is_row(name: &ObjectName) -> bool {
    matches!(name.0.as_slice(), [ObjectNamePart::Identifier(ident)]
        if ident.quote_style.is_none() && ident.value.eq_ignore_ascii_case("row"))
}

/// Writing part of a column from the column itself is not a self-assignment:
/// a slice of itself can shift elements on every replay.
fn without_self(form: SqlValueForm, column: &str) -> SqlValueForm {
    let each = |args: Vec<SqlValueForm>| {
        args.into_iter()
            .map(|arg| without_self(arg, column))
            .collect()
    };
    match form {
        SqlValueForm::SelfRef { column: name } if name.eq_ignore_ascii_case(column) => {
            SqlValueForm::Other
        }
        SqlValueForm::Coalesce { args } => SqlValueForm::Coalesce { args: each(args) },
        SqlValueForm::Greatest { args } => SqlValueForm::Greatest { args: each(args) },
        SqlValueForm::Least { args } => SqlValueForm::Least { args: each(args) },
        form => form,
    }
}

pub(in crate::statements) fn column_name(name: &sqlparser::ast::ObjectName) -> String {
    object_name_ident(name).map(ident_key).unwrap_or_default()
}
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
