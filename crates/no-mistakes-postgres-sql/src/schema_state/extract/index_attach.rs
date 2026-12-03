use super::{qualified_name, SqlSchemaEvent, SqlSchemaEventKind};
use crate::schema_state::events::SqlSchemaAttachIndex;
use sqlparser::tokenizer::TokenWithSpan;

fn record(
    tokens: &[TokenWithSpan],
    line: usize,
    source_order: &[usize],
    out: &mut Vec<SqlSchemaEvent>,
) -> bool {
    let Some((parent, partition, if_exists)) = crate::parse::parse_index_attach(tokens) else {
        return false;
    };
    if let (Some(parent), Some(partition)) = (qualified_name(&parent), qualified_name(&partition)) {
        out.push(SqlSchemaEvent {
            line,
            source_order: source_order.to_vec(),
            kind: SqlSchemaEventKind::AttachIndex(SqlSchemaAttachIndex {
                parent,
                partition,
                if_exists,
                conditional: false,
            }),
        });
    }
    true
}

pub(super) fn record_utility(
    statement: &sqlparser::ast::Statement,
    tokens: &[TokenWithSpan],
    line: usize,
    source_order: &[usize],
    out: &mut Vec<SqlSchemaEvent>,
) -> bool {
    super::comment::record_sequence_owner(tokens, line, source_order, out)
        || super::index_rename::record(statement, tokens, line, source_order, out)
        || (matches!(statement, sqlparser::ast::Statement::Discard { .. })
            && record(tokens, line, source_order, out))
}
