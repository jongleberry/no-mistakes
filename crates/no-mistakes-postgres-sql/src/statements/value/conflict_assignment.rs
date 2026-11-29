use super::{from_expr_at, PlaceholderPositions};
use crate::idents::{ident_key, object_name_ident};
use crate::statement_facts::SqlAssignmentFact;
use sqlparser::ast::{Assignment, AssignmentTarget, Expr};

pub(in crate::statements) fn conflict_assignment_at(
    assignment: &Assignment,
    positions: PlaceholderPositions<'_>,
) -> Vec<SqlAssignmentFact> {
    if let (AssignmentTarget::Tuple(columns), Expr::Tuple(values)) =
        (&assignment.target, &assignment.value)
    {
        if columns.len() == values.len() {
            return columns
                .iter()
                .zip(values)
                .map(|(name, expr)| SqlAssignmentFact {
                    column: column_name(name),
                    form: from_expr_at(expr, positions),
                })
                .collect();
        }
    }
    vec![from_assignment_at(assignment, positions)]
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
