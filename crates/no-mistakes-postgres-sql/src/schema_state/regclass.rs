use super::SqlQualifiedName;
use sqlparser::ast::{Expr, Value, ValueWithSpan};

pub(super) enum Reference {
    Name(SqlQualifiedName),
    UnresolvedLiteral,
}

pub(super) fn reference(expression: &Expr) -> Option<Reference> {
    let value = super::oid_literals::literal(expression, "regclass")?;
    if matches!(value.value, Value::Null) {
        return None;
    }
    Some(literal_relation(value).map_or(Reference::UnresolvedLiteral, Reference::Name))
}

fn literal_relation(value: &ValueWithSpan) -> Option<SqlQualifiedName> {
    let literal = value.clone().into_string()?;
    if literal.trim().parse::<u32>().is_ok() {
        return None;
    }
    let parts = crate::decoded_parts(&literal);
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
