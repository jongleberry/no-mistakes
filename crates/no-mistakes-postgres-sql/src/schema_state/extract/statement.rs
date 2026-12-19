use super::super::events::{SqlSchemaEvent, SqlSchemaEventKind};
use super::{alter, comment, create, ident_parts, names, qualified_name, table, views};
use sqlparser::ast::{ObjectType, SequenceOptions, Statement};

pub(super) fn record(
    statement: &Statement,
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    line: usize,
    source_order: Vec<usize>,
    procedural_body: bool,
    out: &mut Vec<SqlSchemaEvent>,
) {
    match statement {
        Statement::CreateSchema {
            schema_name,
            if_not_exists,
            or_replace: false,
            ..
        } => names::record_schema_creation(schema_name, *if_not_exists, line, source_order, out),
        Statement::CreateExtension(_) | Statement::Call(_) => out.push(SqlSchemaEvent::at(
            line,
            source_order,
            SqlSchemaEventKind::OpaqueTypeInventory,
        )),
        Statement::StartTransaction { .. } => out.push(SqlSchemaEvent::at(
            line,
            source_order,
            SqlSchemaEventKind::BeginTransaction,
        )),
        Statement::Commit { chain, .. } => out.push(SqlSchemaEvent::at(
            line,
            source_order,
            SqlSchemaEventKind::CommitTransaction { chain: *chain },
        )),
        Statement::Rollback {
            chain,
            savepoint: None,
            ..
        } => out.push(SqlSchemaEvent::at(
            line,
            source_order,
            SqlSchemaEventKind::RollbackTransaction { chain: *chain },
        )),
        Statement::CreateTable(create) => create::record_create(
            table::extract_create_table(create, tokens, line),
            line,
            source_order,
            out,
        ),
        Statement::CreateServer(server) => {
            if let Some(change) = create::extract_foreign_server(server) {
                out.push(SqlSchemaEvent::at(
                    line,
                    source_order,
                    SqlSchemaEventKind::ForeignServer {
                        change,
                        conditional: false,
                    },
                ));
            }
        }
        Statement::CreateForeignTable(create) => create::record_create(
            create::extract_foreign_table(create, line),
            line,
            source_order,
            out,
        ),
        Statement::AlterTable(alter) => {
            alter::extract_alter_table(alter, tokens, line, &source_order, out);
        }
        Statement::AlterView(view)
            if matches!(
                view.operation,
                sqlparser::ast::AlterViewOperation::RenameColumn { .. }
            ) =>
        {
            views::record_column_rename(view, line, source_order, out);
        }
        Statement::CreateIndex(index) => {
            table::record_create_index(index, tokens, line, source_order, out);
        }
        Statement::Drop {
            object_type:
                object_type @ (ObjectType::Table
                | ObjectType::ForeignTable
                | ObjectType::Index
                | ObjectType::Sequence),
            names,
            if_exists,
            cascade,
            ..
        } => comment::push_drops(names, line, &source_order, out, |name| match object_type {
            ObjectType::Table | ObjectType::ForeignTable => SqlSchemaEventKind::DropTable {
                table: name,
                if_exists: *if_exists,
                cascade: *cascade,
                foreign: matches!(object_type, ObjectType::ForeignTable),
                conditional: false,
            },
            ObjectType::Index => SqlSchemaEventKind::DropIndex {
                name,
                if_exists: *if_exists,
                cascade: *cascade,
            },
            _ => SqlSchemaEventKind::DropSequence {
                name,
                if_exists: *if_exists,
                cascade: *cascade,
            },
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
                out.push(SqlSchemaEvent::at(
                    line,
                    source_order,
                    SqlSchemaEventKind::CreateSequence {
                        name,
                        if_not_exists: *if_not_exists,
                        temporary: *temporary,
                        owned_by,
                    },
                ));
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
        }
        | Statement::AlterSchema(_)
        | Statement::Execute { .. } => {
            comment::push_schema_opaque(statement, line, source_order, out);
        }
        other => comment::record_unmodeled_ddl(other, line, source_order, procedural_body, out),
    }
}
