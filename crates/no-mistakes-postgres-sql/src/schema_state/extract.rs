//! Extract ordered `SqlSchemaEvent` records from sqlparser AST statements.
use super::events::{SqlQualifiedName, SqlSchemaEvent, SqlSchemaEventKind};
use super::model::SchemaCoverageCategory;
use sqlparser::ast::{ObjectType, SequenceOptions, Statement};

mod alter;
mod auxiliary;
mod columns;
mod comment;
mod create;
mod index_attach;
mod index_rename;
mod names;
pub(super) use names::{ident_parts, qualified_name};
mod expression_details;
use expression_details::check_naming_column;

pub(crate) mod search_path;
mod table;
mod views;
pub use views::{view_query_evidence, ViewQueryEvidence};

pub(crate) fn record_statement(
    statement: &Statement,
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    (line, column): (usize, usize),
    source_order: Vec<usize>,
    procedural_body: bool,
    out: &mut Vec<SqlSchemaEvent>,
) {
    let start = out.len();
    record_inner(statement, tokens, line, source_order, procedural_body, out);
    for event in &mut out[start..] {
        event.position_column = column;
    }
}

fn record_inner(
    statement: &Statement,
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    line: usize,
    source_order: Vec<usize>,
    procedural_body: bool,
    out: &mut Vec<SqlSchemaEvent>,
) {
    if let Some(kind) = search_path::extract(statement) {
        out.push(SqlSchemaEvent::at(line, source_order, kind));
        return;
    }
    if views::record_sequence_owner(tokens, line, &source_order, out)
        || index_attach::record_utility(statement, tokens, line, &source_order, out)
    {
        return;
    }
    let auxiliary = auxiliary::events(statement, tokens);
    if !auxiliary.is_empty() {
        out.extend(auxiliary.into_iter().map(|event| {
            SqlSchemaEvent::at(
                line,
                source_order.clone(),
                SqlSchemaEventKind::Auxiliary(Box::new(event)),
            )
        }));
        return;
    }
    match statement {
        Statement::CreateSchema {
            schema_name,
            if_not_exists: false,
            or_replace: false,
            ..
        } => names::record_schema_creation(schema_name, line, source_order, out),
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
            alter::extract_alter_table(alter, tokens, line, &source_order, out)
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
            table::record_create_index(index, tokens, line, source_order, out)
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
            comment::push_schema_opaque(statement, line, source_order, out)
        }
        other => comment::record_unmodeled_ddl(other, line, source_order, procedural_body, out),
    }
}
