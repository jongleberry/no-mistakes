use crate::catalog::parse_postgres_expression;
use no_mistakes_postgres_sql::idents::ident_key;
use sqlparser::ast::{BinaryOperator, CastKind, DataType, Expr, InTarget, Value};

pub(super) fn matches(left: &str, right: &str, is_text_column: impl FnOnce(&str) -> bool) -> bool {
    let (Some(left), Some(right)) = (
        parse_postgres_expression(left),
        parse_postgres_expression(right),
    ) else {
        return false;
    };
    let inputs = if matches!(unnest(&left), Expr::In { .. }) {
        (&left, &right)
    } else {
        (&right, &left)
    };
    let (Some((column, values)), Some((other_column, other_values))) =
        (text_in_list(inputs.0), text_any_array(inputs.1))
    else {
        return false;
    };
    column == other_column && values == other_values && is_text_column(&column)
}

fn text_in_list(expression: &Expr) -> Option<(String, Vec<String>)> {
    let Expr::In {
        expr,
        target: InTarget::List(list),
        negated: false,
        global: false,
    } = unnest(expression)
    else {
        return None;
    };
    let Expr::Identifier(column) = unnest(expr) else {
        return None;
    };
    let values = list.iter().map(string_literal).collect::<Option<_>>()?;
    Some((ident_key(column), values))
}

fn text_any_array(expression: &Expr) -> Option<(String, Vec<String>)> {
    let Expr::AnyOp {
        left,
        compare_op: BinaryOperator::Eq,
        right,
        ..
    } = unnest(expression)
    else {
        return None;
    };
    let (Expr::Identifier(column), Expr::Array(array)) = (unnest(left), unnest(right)) else {
        return None;
    };
    let values = array
        .elem
        .iter()
        .map(text_cast_literal)
        .collect::<Option<_>>()?;
    Some((ident_key(column), values))
}

fn text_cast_literal(expression: &Expr) -> Option<String> {
    let Expr::Cast {
        kind: CastKind::Cast | CastKind::DoubleColon,
        expr,
        data_type: DataType::Text,
        format: None,
    } = unnest(expression)
    else {
        return None;
    };
    string_literal(expr)
}

fn string_literal(expression: &Expr) -> Option<String> {
    let Expr::Value(value) = unnest(expression) else {
        return None;
    };
    let Value::SingleQuotedString(value) = &value.value else {
        return None;
    };
    Some(value.clone())
}

fn unnest(mut expression: &Expr) -> &Expr {
    while let Expr::Nested(inner) = expression {
        expression = inner;
    }
    expression
}
