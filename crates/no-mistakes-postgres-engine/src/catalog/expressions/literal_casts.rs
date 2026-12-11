use no_mistakes_postgres_sql::{
    erased_visit_fn::visit_expressions_mut, idents::ident_key, separate_trailing_sign_operators,
};
use sqlparser::ast::{CastKind, Expr, Value};
use std::ops::ControlFlow;

pub(crate) fn normalize_predicate_expression<'a>(
    expression: &str,
    column_type: &impl Fn(&str) -> Option<&'a str>,
) -> String {
    let separated = separate_trailing_sign_operators(expression);
    let Some(expression) = super::parse_postgres_expression(&separated) else {
        return super::normalize_sql_display(&separated);
    };
    let mut expression = super::super::nesting::strip_redundant_nesting(expression);
    let _ = visit_expressions_mut(&mut expression, |node| {
        if let Expr::BinaryOp { left, op, right } = node {
            if super::super::nesting::is_comparison(op) {
                strip_literal_cast(left, right, column_type);
                strip_literal_cast(right, left, column_type);
            }
        }
        ControlFlow::<()>::Continue(())
    });
    super::normalize_sql_display(&expression.to_string())
}

fn strip_literal_cast<'a>(
    operand: &mut Expr,
    other: &Expr,
    column_type: &impl Fn(&str) -> Option<&'a str>,
) {
    let Expr::Identifier(column) = other else {
        return;
    };
    let Expr::Cast {
        kind: CastKind::Cast | CastKind::DoubleColon,
        expr,
        data_type,
        format: None,
    } = operand
    else {
        return;
    };
    // PostgreSQL resolves an unknown string literal in a comparison to its
    // other operand's type. Preserve typed literals and narrowing typmods.
    if !matches!(expr.as_ref(), Expr::Value(value) if matches!(value.value, Value::SingleQuotedString(_)))
    {
        return;
    }
    let cast_type = data_type.to_string();
    if !cast_type.contains('(')
        && column_type(&ident_key(column)).is_some_and(|expected| {
            super::normalize_sql_display(&cast_type) == super::normalize_sql_display(expected)
        })
    {
        *operand = std::mem::replace(expr.as_mut(), Expr::Value(Value::Null.into()));
    }
}
