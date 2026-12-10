use crate::schema_state::{SqlSchemaEvent, SqlSchemaEventKind};
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct ForeignEvents {
    pub(super) events: Vec<SqlSchemaEvent>,
}

impl ForeignEvents {
    pub(super) fn record(
        &mut self,
        statement: &[&TokenWithSpan],
        ordinal: usize,
        procedural_body: bool,
    ) {
        if !procedural_body {
            self.events.extend(event(statement, ordinal));
        }
    }

    pub(super) fn retain_top_level(&mut self, tokens: &[TokenWithSpan]) {
        if self.events.is_empty() {
            return;
        }
        // Position ordinals count raw semicolons. Keep those ordinals and
        // retain only candidates at parser-backed top-level statement starts.
        let parser = Parser::new(crate::source::dialect_for(tokens))
            .with_tokens_with_locations(tokens.to_vec());
        let mut cursor = 0;
        let mut starts = BTreeSet::new();
        while cursor < tokens.len() {
            let chunk = crate::parse::next_policy_chunk(tokens, &parser, cursor, tokens.len());
            if let Some(first) = tokens[chunk.head]
                .iter()
                .find(|token| !matches!(token.token, Token::Whitespace(_)))
            {
                starts.insert((
                    first.span.start.line as usize,
                    first.span.start.column as usize,
                ));
            }
            cursor = chunk.next;
        }
        self.events
            .retain(|event| starts.contains(&(event.line, event.position_column)));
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
