use crate::schema_state::{SqlSchemaEvent, SqlSchemaEventKind};
use sqlparser::tokenizer::TokenWithSpan;

// sqlparser has no AST for ALTER SERVER RENAME or DROP SERVER/FOREIGN DATA WRAPPER.
pub(super) fn event(
    statement: &[&TokenWithSpan],
    ordinal: usize,
    procedural_body: bool,
) -> Option<SqlSchemaEvent> {
    if procedural_body {
        return None;
    }
    let start = statement.first()?.span.start;
    let change = crate::parse::foreign_server_schema_change(statement)?;
    let mut event = SqlSchemaEvent::at(
        start.line.max(1) as usize,
        vec![ordinal],
        SqlSchemaEventKind::ForeignServer(change),
    );
    event.position_column = start.column.max(1) as usize;
    Some(event)
}
