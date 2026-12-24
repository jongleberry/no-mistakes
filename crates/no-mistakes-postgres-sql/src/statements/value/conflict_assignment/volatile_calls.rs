//! Volatile calls inside a value or a subscript. A name is volatile here when
//! [`from_expr_at`] classifies it so, unqualified or under `pg_catalog`.
use super::super::{from_expr_at, function_arg_exprs, is_volatile_name, PlaceholderPositions};
use crate::idents::{ident_key, unwrap_expr, visit_child_exprs};
use crate::statement_facts::SqlValueForm;
use sqlparser::ast::{Expr, ObjectNamePart};

/// The first volatile call that a replay runs while writing `column` from `value`.
/// A bare name is not a call, and a `COALESCE` stops at the column itself: the
/// arguments after it run only while the column is null.
pub(super) fn first_in_value(
    value: &Expr,
    positions: PlaceholderPositions<'_>,
    column: &str,
) -> Option<String> {
    let value = unwrap_expr(value);
    if let Expr::Function(function) = value {
        if let Some(name) = volatile_name(value, positions) {
            return Some(name);
        }
        if let SqlValueForm::Coalesce { args } = from_expr_at(value, positions) {
            return function_arg_exprs(function)
                .into_iter()
                .zip(args)
                .take_while(|(_, form)| {
                    !matches!(form, SqlValueForm::SelfRef { column: name }
                        if name.eq_ignore_ascii_case(column))
                })
                .find_map(|(argument, _)| first_in_value(argument, positions, column));
        }
    }
    let mut found = None;
    visit_child_exprs(value, &mut |child| {
        if found.is_none() {
            found = first_in_value(child, positions, column);
        }
    });
    found
}

/// Every outermost volatile name in `expr`, outside subqueries.
pub(super) fn within(
    expr: &Expr,
    positions: PlaceholderPositions<'_>,
    found: &mut impl FnMut(String),
) {
    match volatile_name(expr, positions) {
        Some(name) => found(name),
        None => visit_child_exprs(expr, &mut |child| within(child, positions, found)),
    }
}

fn volatile_name(expr: &Expr, positions: PlaceholderPositions<'_>) -> Option<String> {
    match from_expr_at(expr, positions) {
        SqlValueForm::Volatile { name } => Some(name),
        _ => catalog_volatile(expr),
    }
}

/// `pg_catalog.random()` is the built-in under its qualified name.
fn catalog_volatile(expr: &Expr) -> Option<String> {
    let Expr::Function(function) = expr else {
        return None;
    };
    let [ObjectNamePart::Identifier(schema), ObjectNamePart::Identifier(name)] =
        function.name.0.as_slice()
    else {
        return None;
    };
    let name = ident_key(name);
    (ident_key(schema) == "pg_catalog" && is_volatile_name(&name)).then_some(name)
}
