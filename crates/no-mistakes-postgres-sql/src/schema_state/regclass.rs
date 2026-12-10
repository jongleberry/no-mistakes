use super::SqlQualifiedName;
use sqlparser::ast::{Expr, Value, ValueWithSpan};

pub(crate) enum Reference {
    Name(SqlQualifiedName),
    UnresolvedLiteral,
}

pub(crate) fn reference(expression: &Expr) -> Option<Reference> {
    literal_reference(super::oid_literals::literal(expression, "regclass")?)
}

pub(super) fn literal_reference(value: &ValueWithSpan) -> Option<Reference> {
    let literal = value.clone().into_string();
    if matches!(value.value, Value::Null) || literal.as_deref() == Some("-") {
        return None;
    }
    Some(
        literal
            .as_deref()
            .and_then(literal_relation)
            .map_or(Reference::UnresolvedLiteral, Reference::Name),
    )
}

fn literal_relation(literal: &str) -> Option<SqlQualifiedName> {
    if literal.trim().parse::<u32>().is_ok() {
        return None;
    }
    let parts = crate::decoded_parts(literal);
    match parts.as_slice() {
        [name] => Some(SqlQualifiedName {
            schema: None,
            name: name.clone(),
        }),
        [schema, name] => Some(SqlQualifiedName {
            schema: Some(schema.clone()),
            name: name.clone(),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
