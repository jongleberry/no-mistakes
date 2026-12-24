use super::super::ident_parts;
use crate::schema_state::events::{OpaqueTablePresence, SqlSchemaEvent, SqlSchemaEventKind};
use crate::schema_state::model::SchemaCoverageCategory;
use sqlparser::ast::{AlterSchemaOperation, Statement};

pub(in crate::schema_state::extract) fn push_schema_opaque(
    statement: &Statement,
    line: usize,
    source_order: Vec<usize>,
    out: &mut Vec<SqlSchemaEvent>,
) {
    let (reason, table_presence) = match statement {
        Statement::AlterSchema(alter_schema) => {
            let mut destinations = Vec::new();
            let mut ambiguous = false;
            for operation in &alter_schema.operations {
                if let AlterSchemaOperation::Rename { name } = operation {
                    match ident_parts(name).as_slice() {
                        [dest] => destinations.push(dest.clone()),
                        _ => ambiguous = true,
                    }
                }
            }
            let presence = if ambiguous || destinations.len() > 1 {
                OpaqueTablePresence::All
            } else if let Some(dest) = destinations.pop() {
                match ident_parts(&alter_schema.name).as_slice() {
                    [source] => OpaqueTablePresence::RenameSchema(source.clone(), dest),
                    _ => OpaqueTablePresence::All,
                }
            } else {
                OpaqueTablePresence::None
            };
            (
                "ALTER SCHEMA is not statically modeled and may affect schema-wide resolution",
                presence,
            )
        }
        Statement::Execute { .. } => (
            "dynamic EXECUTE cannot be replayed statically",
            OpaqueTablePresence::All,
        ),
        Statement::Drop { names, .. } => (
            "cascading schema drop has schema-wide effects",
            OpaqueTablePresence::DroppedSchemas(names.iter().flat_map(ident_parts).collect()),
        ),
        _ => return,
    };
    push_opaque(line, source_order, reason, table_presence, out);
}

pub(in crate::schema_state::extract) fn push_opaque(
    line: usize,
    source_order: Vec<usize>,
    reason: &str,
    table_presence: OpaqueTablePresence,
    out: &mut Vec<SqlSchemaEvent>,
) {
    out.push(SqlSchemaEvent::at(
        line,
        source_order,
        SqlSchemaEventKind::Opaque {
            target: None,
            categories: SchemaCoverageCategory::ALL.to_vec(),
            reason: reason.to_string(),
            table_presence,
            opaque_query: false,
        },
    ));
}
