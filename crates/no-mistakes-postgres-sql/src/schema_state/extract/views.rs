use super::names::{ident_parts, qualified_name};
use crate::idents::ident_key;
use crate::schema_state::{SqlSchemaEvent, SqlSchemaEventKind, SqlSchemaTableMutation};
use sqlparser::ast::{AlterView, AlterViewOperation};

pub(super) fn record_column_rename(
    view: &AlterView,
    line: usize,
    source_order: Vec<usize>,
    out: &mut Vec<SqlSchemaEvent>,
) {
    if let AlterViewOperation::RenameColumn {
        old_column_name,
        new_column_name,
    } = &view.operation
    {
        if let Some(table) = qualified_name(&view.name) {
            out.push(SqlSchemaEvent::at(
                line,
                source_order,
                SqlSchemaEventKind::AlterTable {
                    table,
                    if_exists: view.if_exists,
                    only: true,
                    mutation: SqlSchemaTableMutation::RenameColumn {
                        old: ident_key(old_column_name),
                        new: ident_key(new_column_name),
                    },
                },
            ));
        }
    }
}

pub(super) fn record_sequence_owner(
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    line: usize,
    source_order: &[usize],
    out: &mut Vec<SqlSchemaEvent>,
) -> bool {
    if let Some((name, if_exists, owner)) = crate::parse::sequence_owner(tokens) {
        if let Some(name) = qualified_name(&name) {
            out.push(SqlSchemaEvent::at(
                line,
                source_order.to_vec(),
                SqlSchemaEventKind::AlterSequenceOwner {
                    name,
                    if_exists,
                    owner: owner.as_ref().map(ident_parts),
                },
            ));
        }
        return true;
    }
    false
}
