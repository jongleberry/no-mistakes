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
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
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
    if comment::record_sequence_owner(tokens, line, &source_order, out) {
        return;
    }
    match statement {
        Statement::StartTransaction { .. } => out.push(SqlSchemaEvent {
            line,
            source_order,
            kind: SqlSchemaEventKind::BeginTransaction,
        }),
        Statement::Commit { chain, .. }
        | Statement::Rollback {
            chain,
            savepoint: None,
            ..
        } => out.push(SqlSchemaEvent {
            line,
            source_order,
            kind: SqlSchemaEventKind::CommitTransaction { chain: *chain },
        }),
        Statement::CreateTable(create) => {
            if let Some((event, has_unsupported)) = table::extract_create_table(create, line) {
                let target = event.table.clone();
                out.push(SqlSchemaEvent {
                    line,
                    source_order: source_order.clone(),
                    kind: SqlSchemaEventKind::CreateTable(event),
                });
                if has_unsupported {
                    out.push(SqlSchemaEvent {
                        line,
                        source_order,
                        kind: SqlSchemaEventKind::Opaque {
                            target: Some(target),
                            categories: vec![
                                SchemaCoverageCategory::Constraints,
                                SchemaCoverageCategory::Indexes,
                            ],
                            reason: "unsupported table constraint is not statically modeled"
                                .to_string(),
                        },
                    });
                }
            }
        }
        Statement::AlterTable(alter) => alter::extract_alter_table(alter, line, &source_order, out),
        Statement::Drop {
            object_type: ObjectType::Table,
            names,
            if_exists,
            cascade,
            ..
        } => comment::push_drops(names, line, &source_order, out, |table| {
            SqlSchemaEventKind::DropTable {
                table,
                if_exists: *if_exists,
                cascade: *cascade,
            }
        }),
        Statement::CreateIndex(index) => {
            if let Some(event) = table::extract_create_index(index) {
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
        } => comment::push_drops(names, line, &source_order, out, |name| {
            SqlSchemaEventKind::DropIndex {
                name,
                if_exists: *if_exists,
                cascade: *cascade,
            }
        }),
        Statement::Drop {
            object_type: ObjectType::Sequence,
            names,
            if_exists,
            cascade,
            ..
        } => comment::push_drops(names, line, &source_order, out, |name| {
            SqlSchemaEventKind::DropSequence {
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
                    SequenceOptions::OwnedBy(owner) => Some(owner.as_ref().map(ident_parts)),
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
            object_type: ObjectType::Schema | ObjectType::Type,
            cascade: true,
            ..
        } => comment::push_opaque(
            line,
            source_order,
            "cascading schema or type drop has schema-wide effects",
            out,
        ),
        Statement::Execute { .. } => comment::push_opaque(
            line,
            source_order,
            "dynamic EXECUTE cannot be replayed statically",
            out,
        ),
        other => comment::record_unmodeled_ddl(other, line, source_order, out),
    }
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
