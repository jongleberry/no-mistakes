use super::{pg_type::format_function_type, SqlQualifiedName};
use sqlparser::ast::{DataType, Expr, Value, ValueWithSpan};

pub(super) enum Reference {
    Name(SqlQualifiedName),
    UnresolvedLiteral,
}

pub(super) fn reference(expression: &Expr) -> Option<Reference> {
    let (data_type, value) = match expression {
        Expr::Cast {
            data_type, expr, ..
        } => {
            let Expr::Value(value) = crate::idents::unwrap_expr(expr) else {
                return None;
            };
            (data_type, value)
        }
        Expr::TypedString(typed) => (&typed.data_type, &typed.value),
        _ => return None,
    };
    if !matches!(data_type, DataType::Regclass)
        && !(matches!(data_type, DataType::Custom(..))
            && format_function_type(data_type) == "regclass")
    {
        return None;
    }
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
