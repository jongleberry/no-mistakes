use crate::idents::ident_key;
use crate::schema_state::events::{SqlQualifiedName, SqlSchemaEvent, SqlSchemaEventKind};
use sqlparser::ast::{ObjectName, SchemaName};

pub(super) fn record_schema_creation(
    schema: &SchemaName,
    line: usize,
    source_order: Vec<usize>,
    out: &mut Vec<SqlSchemaEvent>,
) {
    let name = match schema {
        SchemaName::Simple(name) | SchemaName::NamedAuthorization(name, _) => {
            let [part] = name.0.as_slice() else { return };
            let Some(ident) = part.as_ident() else { return };
            ident_key(ident)
        }
        SchemaName::UnnamedAuthorization(_) => return,
    };
    out.push(SqlSchemaEvent::at(
        line,
        source_order,
        SqlSchemaEventKind::CreateSchema {
            name,
            conditional: false,
        },
    ));
}

pub(in crate::schema_state) fn ident_parts(name: &ObjectName) -> Vec<String> {
    name.0
        .iter()
        .filter_map(|part| part.as_ident().map(ident_key))
        .collect()
}

pub(in crate::schema_state) fn qualified_name(name: &ObjectName) -> Option<SqlQualifiedName> {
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
