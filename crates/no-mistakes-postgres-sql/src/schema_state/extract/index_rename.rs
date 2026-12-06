use super::{qualified_name, SqlSchemaEvent, SqlSchemaEventKind};
use crate::schema_state::events::SqlSchemaRenameIndex;
use sqlparser::ast::{AlterIndexOperation, Statement};
use sqlparser::tokenizer::TokenWithSpan;

pub(super) fn extract(
    statement: &Statement,
    tokens: &[TokenWithSpan],
) -> Option<SqlSchemaEventKind> {
    let Statement::AlterIndex {
        name,
        operation: AlterIndexOperation::RenameIndex { index_name },
    } = statement
    else {
        return None;
    };
    Some(SqlSchemaEventKind::RenameIndex(SqlSchemaRenameIndex {
        name: qualified_name(name)?,
        new: qualified_name(index_name)?.name,
        if_exists: crate::parse::index_rename_if_exists(tokens),
        conditional: false,
    }))
}

pub(super) fn record(
    statement: &Statement,
    tokens: &[TokenWithSpan],
    line: usize,
    source_order: &[usize],
    out: &mut Vec<SqlSchemaEvent>,
) -> bool {
    let Some(kind) = extract(statement, tokens) else {
        return false;
    };
    out.push(SqlSchemaEvent {
        line,
        source_order: source_order.to_vec(),
        kind,
    });
    true
}
