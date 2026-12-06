use super::names::{ident_parts, qualified_name};
use crate::schema_state::{SqlSchemaEvent, SqlSchemaEventKind};

pub(super) fn record_sequence_owner(
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    line: usize,
    source_order: &[usize],
    out: &mut Vec<SqlSchemaEvent>,
) -> bool {
    if let Some((name, if_exists, owner)) = crate::parse::sequence_owner(tokens) {
        if let Some(name) = qualified_name(&name) {
            out.push(SqlSchemaEvent {
                line,
                source_order: source_order.to_vec(),
                kind: SqlSchemaEventKind::AlterSequenceOwner {
                    name,
                    if_exists,
                    owner: owner.as_ref().map(ident_parts),
                },
            });
        }
        return true;
    }
    false
}
