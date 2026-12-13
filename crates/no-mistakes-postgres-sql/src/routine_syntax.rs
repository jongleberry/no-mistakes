//! Specialized PostgreSQL syntax that can still resolve as a routine call.
use sqlparser::ast::{CeilFloorKind, DateTimeField, Expr, TableFactor, Value};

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

/// Whether PostgreSQL's catalog-only multi-array `UNNEST` rewrite also has
/// arguments proven not to execute user code while the arrays are built.
/// Only arrays of plain literals qualify: casts can run domain CHECKs, and
/// other expressions can hide user-defined input, output, operator, or cast code.
pub(crate) fn inventory_safe_multi_unnest(factor: &TableFactor) -> bool {
    catalog_only_arrays(factor).is_some_and(|arrays| arrays.iter().all(plain_literal_array))
}

/// PostgreSQL rewrites typeless multi-array `UNNEST` into explicit catalog calls,
/// so it cannot resolve to a user-defined `unnest` overload. Typed column definition
/// lists are outside that proven rewrite and stay conservative.
fn catalog_only_arrays(factor: &TableFactor) -> Option<&[Expr]> {
    let TableFactor::UNNEST {
        array_exprs, alias, ..
    } = factor
    else {
        return None;
    };
    let typed_column = alias.as_ref().is_some_and(|alias| {
        alias
            .columns
            .iter()
            .any(|column| column.data_type.is_some())
    });
    (array_exprs.len() > 1 && !typed_column).then_some(array_exprs.as_slice())
}

fn plain_literal_array(expr: &Expr) -> bool {
    let Expr::Array(array) = expr else {
        return false;
    };
    array.elem.iter().all(|element| {
        matches!(
            element,
            Expr::Value(value) if !matches!(&value.value, Value::Placeholder(_))
        )
    })
}
