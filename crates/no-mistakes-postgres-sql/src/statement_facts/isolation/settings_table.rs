use crate::idents::{ident_key, object_name_ident, unwrap_expr};
use sqlparser::ast::{AssignmentTarget, BinaryOperator, Expr, TableFactor, Update, Value};

pub(super) fn may_change_default(update: &Update) -> bool {
    let TableFactor::Table { name, .. } = &update.table.relation else {
        return false;
    };
    let name_parts = match name.0.as_slice() {
        [database, rest @ ..] if name.0.len() == 3 && database.as_ident().is_some() => rest,
        parts => parts,
    };
    let matches_name = |part: &sqlparser::ast::ObjectNamePart, expected| {
        part.as_ident()
            .is_some_and(|name| ident_key(name) == expected)
    };
    let catalog_settings = match name_parts {
        [table] => matches_name(table, "pg_settings"),
        [schema, table] => matches_name(schema, "pg_catalog") && matches_name(table, "pg_settings"),
        _ => false,
    };
    if !catalog_settings {
        return false;
    }
    let assigns_setting = update.assignments.iter().any(|assignment| {
        let columns = match &assignment.target {
            AssignmentTarget::ColumnName(column) => std::slice::from_ref(column),
            AssignmentTarget::Tuple(columns) => columns.as_slice(),
        };
        columns.iter().any(|column| {
            object_name_ident(column).is_some_and(|name| ident_key(name) == "setting")
        })
    });
    assigns_setting
        && (update.from.is_some()
            || !update.table.joins.is_empty()
            || update.selection.as_ref().is_none_or(may_select_default))
}

fn may_select_default(expr: &Expr) -> bool {
    match unwrap_expr(expr) {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::And,
            right,
        } => may_select_default(left) && may_select_default(right),
        Expr::BinaryOp {
            left,
            op: BinaryOperator::Eq,
            right,
        } => select_default(left, right)
            .or_else(|| select_default(right, left))
            .unwrap_or(true),
        _ => true,
    }
}

fn select_default(column: &Expr, value: &Expr) -> Option<bool> {
    let name = match unwrap_expr(column) {
        Expr::Identifier(name) => name,
        Expr::CompoundIdentifier(parts) => parts.last()?,
        _ => return None,
    };
    let Expr::Value(value) = unwrap_expr(value) else {
        return None;
    };
    match &value.value {
        Value::SingleQuotedString(value) if ident_key(name) == "name" => {
            Some(value.eq_ignore_ascii_case("default_transaction_isolation"))
        }
        _ => None,
    }
}
