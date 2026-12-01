use super::{from_expr_at, PlaceholderPositions};
use crate::idents::{ident_key, object_name_ident};
use crate::statement_facts::SqlAssignmentFact;
use sqlparser::ast::{Assignment, AssignmentTarget, Expr};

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

pub(in crate::statements) fn from_assignment_at(
    assignment: &Assignment,
    positions: PlaceholderPositions<'_>,
) -> SqlAssignmentFact {
    SqlAssignmentFact {
        column: assignment_column(&assignment.target),
        form: from_expr_at(&assignment.value, positions),
    }
}

fn assignment_column(target: &AssignmentTarget) -> String {
    match target {
        AssignmentTarget::ColumnName(name) => column_name(name),
        AssignmentTarget::Tuple(names) => names
            .first()
            .map(column_name)
            .unwrap_or_else(|| "?".to_string()),
    }
}

pub(in crate::statements) fn column_name(name: &sqlparser::ast::ObjectName) -> String {
    object_name_ident(name).map(ident_key).unwrap_or_default()
}
