//! Assigned values that a replay computes from the same input again.

use super::super::{
    builtin_function_ident, from_expr_at, function_arg_exprs, PlaceholderPositions,
};
use crate::statement_facts::SqlValueForm;
use sqlparser::ast::{
    BinaryOperator, CastKind, CeilFloorKind, DataType, DateTimeField, Expr, Function, FunctionArg,
    FunctionArgExpr, FunctionArguments, UnaryOperator,
};

/// Built-in functions and expressions that give one result for one input.
#[rustfmt::skip]
const IMMUTABLE: &[&str] = &[
    "abs", "btrim", "ceil", "ceiling", "char_length", "coalesce", "floor", "greatest", "initcap",
    "least", "left", "length", "lower", "lpad", "ltrim", "md5", "nullif", "regexp_replace",
    "replace", "reverse", "right", "round", "rpad", "rtrim", "split_part", "substr", "translate",
    "trunc", "upper",
];

/// Marks each part of `form` that is `Other` only because it computes from repeated input.
pub(super) fn with_computed(
    form: SqlValueForm,
    expr: &Expr,
    positions: PlaceholderPositions<'_>,
) -> SqlValueForm {
    let expr = crate::idents::unwrap_expr(expr);
    let each = |args: Vec<SqlValueForm>| {
        let Expr::Function(function) = expr else {
            return args;
        };
        args.into_iter()
            .zip(function_arg_exprs(function))
            .map(|(arg, expr)| with_computed(arg, expr, positions))
            .collect()
    };
    match form {
        SqlValueForm::Other if is_computed(expr, positions) => SqlValueForm::Computed,
        SqlValueForm::Coalesce { args } => SqlValueForm::Coalesce { args: each(args) },
        SqlValueForm::Greatest { args } => SqlValueForm::Greatest { args: each(args) },
        SqlValueForm::Least { args } => SqlValueForm::Least { args: each(args) },
        form => form,
    }
}

/// Whether `expr` reads only constants and `EXCLUDED` columns, through listed operations.
/// Any other form is unproven.
fn is_computed(expr: &Expr, positions: PlaceholderPositions<'_>) -> bool {
    let of = |expr: &Expr| is_computed(expr, positions);
    match expr {
        Expr::Nested(inner)
        | Expr::UnaryOp {
            op: UnaryOperator::Plus | UnaryOperator::Minus | UnaryOperator::Not,
            expr: inner,
        }
        | Expr::Ceil {
            expr: inner,
            field: CeilFloorKind::DateTimeField(DateTimeField::NoDateTime),
        }
        | Expr::Floor {
            expr: inner,
            field: CeilFloorKind::DateTimeField(DateTimeField::NoDateTime),
        } => of(inner),
        Expr::BinaryOp {
            left,
            op:
                BinaryOperator::Plus
                | BinaryOperator::Minus
                | BinaryOperator::Multiply
                | BinaryOperator::Divide
                | BinaryOperator::Modulo
                | BinaryOperator::StringConcat,
            right,
        } => of(left) && of(right),
        Expr::Cast {
            kind: CastKind::Cast | CastKind::DoubleColon,
            expr: inner,
            data_type,
            format: None,
        } => has_fixed_input(data_type) && of(inner),
        Expr::Trim {
            expr: inner,
            trim_what,
            trim_characters: None,
            ..
        } => of(inner) && trim_what.as_deref().is_none_or(of),
        Expr::Substring {
            expr: inner,
            substring_from,
            substring_for,
            ..
        } => {
            of(inner)
                && substring_from.as_deref().is_none_or(of)
                && substring_for.as_deref().is_none_or(of)
        }
        Expr::Function(function) if is_immutable(function) => {
            plain_arguments(function).is_some_and(|args| args.into_iter().all(of))
        }
        _ => matches!(
            from_expr_at(expr, positions),
            SqlValueForm::Literal | SqlValueForm::Null | SqlValueForm::Excluded { .. }
        ),
    }
}

fn is_immutable(function: &Function) -> bool {
    builtin_function_ident(function)
        .is_some_and(|ident| IMMUTABLE.contains(&ident.value.to_ascii_lowercase().as_str()))
}

/// The arguments of a call that has nothing but positional ones.
fn plain_arguments(function: &Function) -> Option<Vec<&Expr>> {
    let FunctionArguments::List(list) = &function.args else {
        return None;
    };
    list.args
        .iter()
        .map(|arg| match arg {
            FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) => Some(expr),
            _ => None,
        })
        .collect()
}

/// Date and time types are left out: `'tomorrow 08:00'::timestamptz` is another value each day.
fn has_fixed_input(data_type: &DataType) -> bool {
    matches!(
        data_type,
        DataType::Bool
            | DataType::Boolean
            | DataType::SmallInt(None)
            | DataType::Int2(None)
            | DataType::Int(None)
            | DataType::Integer(None)
            | DataType::Int4(None)
            | DataType::BigInt(None)
            | DataType::Int8(None)
            | DataType::Numeric(_)
            | DataType::Decimal(_)
            | DataType::Real
            | DataType::Float4
            | DataType::Float8
            | DataType::DoublePrecision
            | DataType::Text
            | DataType::Varchar(_)
            | DataType::CharacterVarying(_)
            | DataType::Uuid
            | DataType::JSON
            | DataType::JSONB
    )
}
