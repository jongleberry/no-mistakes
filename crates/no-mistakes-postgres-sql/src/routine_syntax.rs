//! Specialized PostgreSQL syntax that can still resolve as a routine call.
use sqlparser::ast::{CeilFloorKind, DateTimeField, Expr, TableFactor};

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

/// Whether PostgreSQL rewrites a multi-array `UNNEST` table factor into explicit
/// catalog calls, so it cannot resolve to a user-defined `unnest` overload.
/// Typed column definition lists are outside that proven rewrite and stay conservative.
pub(crate) fn catalog_only_multi_unnest(factor: &TableFactor) -> bool {
    let TableFactor::UNNEST {
        array_exprs, alias, ..
    } = factor
    else {
        return false;
    };
    let typed_column = alias.as_ref().is_some_and(|alias| {
        alias
            .columns
            .iter()
            .any(|column| column.data_type.is_some())
    });
    array_exprs.len() > 1 && !typed_column
}
