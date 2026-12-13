//! Specialized PostgreSQL syntax that can still resolve as a routine call.
use sqlparser::ast::{CeilFloorKind, DateTimeField, Expr};

/// Whether sqlparser represents an ordinary bare routine call with a specialized
/// expression node. PostgreSQL keyword syntax is excluded: it keeps resolving to the
/// catalog implementation instead of a user overload.
pub(crate) fn overloadable_builtin_form(expr: &Expr) -> bool {
    match expr {
        Expr::Ceil { field, .. } | Expr::Floor { field, .. } => matches!(
            field,
            CeilFloorKind::Scale(_) | CeilFloorKind::DateTimeField(DateTimeField::NoDateTime)
        ),
        Expr::Substring {
            substring_from,
            substring_for,
            special,
            ..
        } => *special || (substring_from.is_none() && substring_for.is_none()),
        _ => false,
    }
}
