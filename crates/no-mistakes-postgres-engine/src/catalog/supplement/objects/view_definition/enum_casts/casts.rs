use super::LiteralType;
use no_mistakes_postgres_sql::{
    idents::{ident_key, unwrap_expr},
    SchemaState,
};
use sqlparser::ast::{DataType, Expr, Value};

pub(super) fn literal_cast(expr: &Expr, schema: &str, state: &SchemaState) -> Option<LiteralType> {
    let Expr::Cast {
        expr: inner,
        data_type,
        ..
    } = expr
    else {
        return None;
    };
    if !matches!(
        inner.as_ref(),
        Expr::Value(value) if matches!(value.value, Value::SingleQuotedString(_))
    ) {
        return None;
    }
    if matches!(data_type, DataType::Text) {
        return Some(LiteralType::Text);
    }
    let DataType::Custom(name, modifiers) = data_type else {
        return None;
    };
    if !modifiers.is_empty() {
        return None;
    }
    let parts = name
        .0
        .iter()
        .filter_map(|part| part.as_ident().map(ident_key))
        .collect::<Vec<_>>();
    let target = match parts.as_slice() {
        [name] => (schema.to_string(), name.clone()),
        [schema, name] => (schema.clone(), name.clone()),
        _ => return None,
    };
    state
        .enums
        .contains_key(&target)
        .then_some(LiteralType::Enum(target.0, target.1))
}

pub(super) fn remove_cast(expr: &mut Expr) {
    let original = std::mem::replace(expr, Expr::Value(Value::Null.with_empty_span()));
    if let Expr::Cast { expr: inner, .. } = original {
        *expr = *inner;
    }
}

pub(super) fn text_cast_operand(expr: &Expr) -> Option<&Expr> {
    match unwrap_expr(expr) {
        Expr::Cast {
            expr,
            data_type: DataType::Text,
            ..
        } => Some(expr),
        _ => None,
    }
}

pub(super) fn is_text_literal(expr: &Expr) -> bool {
    let literal = text_cast_operand(expr).unwrap_or(expr);
    matches!(
        unwrap_expr(literal),
        Expr::Value(value) if matches!(value.value, Value::SingleQuotedString(_))
    )
}
