use crate::parse::StatementBoundary;
use crate::schema_state::{SqlSchemaEvent, SqlSchemaEventKind};
use sqlparser::tokenizer::{Token, TokenWithSpan};

#[derive(Default)]
pub(super) struct ForeignEvents {
    boundary: StatementBoundary,
    inside_statement: bool,
    pub(super) events: Vec<SqlSchemaEvent>,
}

impl ForeignEvents {
    pub(super) fn record(
        &mut self,
        statement: &[&TokenWithSpan],
        ordinal: usize,
        procedural_body: bool,
    ) {
        if procedural_body {
            return;
        }
        if !self.inside_statement {
            self.events.extend(event(statement, ordinal));
        }
        // Position ordinals count raw semicolons. Keep the same ordinals,
        // but recognize DDL only at a routine-aware statement boundary.
        for token in statement {
            self.boundary.terminator(&token.token);
        }
        self.inside_statement = !self.boundary.terminator(&Token::SemiColon);
    }
}

// sqlparser has no AST for these server and foreign-data-wrapper changes.
fn event(statement: &[&TokenWithSpan], ordinal: usize) -> Option<SqlSchemaEvent> {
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
