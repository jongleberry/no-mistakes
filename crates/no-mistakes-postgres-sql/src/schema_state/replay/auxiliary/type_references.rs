use crate::idents::ident_key;
use crate::schema_state::SqlQualifiedName;
use sqlparser::ast::{ArrayElemTypeDef, DataType, Expr};

pub(super) fn cast_type(expression: &Expr) -> Option<SqlQualifiedName> {
    let mut data_type = match expression {
        Expr::Cast { data_type, .. } => data_type,
        Expr::TypedString(typed) => &typed.data_type,
        _ => return None,
    };
    while let DataType::Array(
        ArrayElemTypeDef::SquareBracket(element, _) | ArrayElemTypeDef::Qualified(element, _),
    ) = data_type
    {
        data_type = element;
    }
    let DataType::Custom(name, _) = data_type else {
        return None;
    };
    let mut parts = name
        .0
        .iter()
        .rev()
        .map(|part| part.as_ident().map(ident_key));
    Some(SqlQualifiedName {
        name: parts.next()??,
        schema: parts.next().flatten(),
    })
}

pub(super) fn relation_type(data_type: &str) -> Option<SqlQualifiedName> {
    let parts = crate::decoded_parts(data_type.strip_suffix("[]").unwrap_or(data_type));
    match parts.as_slice() {
        [name] if super::type_uses_search_path(data_type) => Some(SqlQualifiedName {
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
