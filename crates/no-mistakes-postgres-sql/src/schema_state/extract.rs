//! Extract ordered `SqlSchemaEvent` records from sqlparser AST statements.
use super::events::{SqlQualifiedName, SqlSchemaEvent, SqlSchemaEventKind};
use super::model::SchemaCoverageCategory;
use crate::idents::ident_key;
use sqlparser::ast::{ObjectName, ObjectType, SequenceOptions, Statement};

mod alter;
mod columns;
mod comment;
mod search_path;
mod table;

pub(crate) fn record_statement(
    statement: &Statement,
    line: usize,
    source_order: Vec<usize>,
    out: &mut Vec<SqlSchemaEvent>,
) {
    if let Some(kind) = search_path::extract(statement) {
        out.push(SqlSchemaEvent {
            line,
            source_order,
            kind,
        });
        return;
    }
    match statement {
        Statement::CreateTable(create) => {
            if let Some(event) = table::extract_create_table(create, line) {
                out.push(SqlSchemaEvent {
                    line,
                    source_order,
                    kind: SqlSchemaEventKind::CreateTable(event),
                });
            }
        }
        Statement::AlterTable(alter) => alter::extract_alter_table(alter, line, &source_order, out),
        Statement::Drop {
            object_type: ObjectType::Table,
            names,
            if_exists,
            cascade,
            ..
        } => push_drops(names, line, &source_order, out, |table| {
            SqlSchemaEventKind::DropTable {
                table,
                if_exists: *if_exists,
                cascade: *cascade,
            }
        }),
        Statement::CreateIndex(index) => {
            if let Some(event) = search_path::extract_create_index(index) {
                out.push(SqlSchemaEvent {
                    line,
                    source_order,
                    kind: SqlSchemaEventKind::CreateIndex(event),
                });
            }
        }
        Statement::Drop {
            object_type: ObjectType::Index,
            names,
            if_exists,
            cascade,
            ..
        } => push_drops(names, line, &source_order, out, |name| {
            SqlSchemaEventKind::DropIndex {
                name,
                if_exists: *if_exists,
                cascade: *cascade,
            }
        }),
        Statement::CreateSequence {
            temporary,
            if_not_exists,
            name,
            sequence_options,
        } => {
            if let Some(name) = qualified_name(name) {
                let owned_by = sequence_options.iter().find_map(|opt| match opt {
                    SequenceOptions::OwnedBy(Some(owner)) => Some(ident_parts(owner)),
                    _ => None,
                });
                out.push(SqlSchemaEvent {
                    line,
                    source_order,
                    kind: SqlSchemaEventKind::CreateSequence {
                        name,
                        if_not_exists: *if_not_exists,
                        temporary: *temporary,
                        owned_by,
                    },
                });
            }
        }
        Statement::Comment {
            object_type,
            object_name,
            comment,
            ..
        } => comment::record_comment(
            *object_type,
            object_name,
            comment.as_deref(),
            line,
            source_order,
            out,
        ),
        Statement::Drop {
            object_type: ObjectType::Schema,
            cascade: true,
            ..
        } => push_opaque(
            line,
            source_order,
            "DROP SCHEMA CASCADE has schema-wide effects",
            out,
        ),
        Statement::Execute { .. } => push_opaque(
            line,
            source_order,
            "dynamic EXECUTE cannot be replayed statically",
            out,
        ),
        _ => {}
    }
}

fn push_drops(
    names: &[ObjectName],
    line: usize,
    source_order: &[usize],
    out: &mut Vec<SqlSchemaEvent>,
    make: impl Fn(SqlQualifiedName) -> SqlSchemaEventKind,
) {
    for name in names {
        if let Some(qualified) = qualified_name(name) {
            out.push(SqlSchemaEvent {
                line,
                source_order: source_order.to_vec(),
                kind: make(qualified),
            });
        }
    }
}

fn push_opaque(line: usize, source_order: Vec<usize>, reason: &str, out: &mut Vec<SqlSchemaEvent>) {
    out.push(SqlSchemaEvent {
        line,
        source_order,
        kind: SqlSchemaEventKind::Opaque {
            target: None,
            categories: SchemaCoverageCategory::ALL.to_vec(),
            reason: reason.to_string(),
        },
    });
}

pub(super) fn ident_parts(name: &ObjectName) -> Vec<String> {
    name.0
        .iter()
        .filter_map(|part| part.as_ident().map(ident_key))
        .collect()
}

pub(super) fn qualified_name(name: &ObjectName) -> Option<SqlQualifiedName> {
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
