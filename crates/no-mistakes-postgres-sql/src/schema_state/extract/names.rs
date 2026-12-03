use crate::idents::ident_key;
use crate::schema_state::events::SqlQualifiedName;
use sqlparser::ast::ObjectName;

pub(in crate::schema_state::extract) fn ident_parts(name: &ObjectName) -> Vec<String> {
    name.0
        .iter()
        .filter_map(|part| part.as_ident().map(ident_key))
        .collect()
}

pub(in crate::schema_state::extract) fn qualified_name(
    name: &ObjectName,
) -> Option<SqlQualifiedName> {
    let parts = ident_parts(name);
    match parts.as_slice() {
        [name] => Some(SqlQualifiedName {
            schema: None,
            name: name.clone(),
        }),
        [.., schema, name] => Some(SqlQualifiedName {
            schema: Some(schema.clone()),
            name: name.clone(),
        }),
        [] => None,
    }
}
