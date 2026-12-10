use super::coordinates::{body_position, OrderIndex};
use crate::migration::dynamic::execution::ExecutionState;
use crate::schema_state::{SqlSchemaEvent, SqlSchemaEventKind};
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct ForeignEvents {
    events: Vec<ForeignEvent>,
    rollbackable: BTreeMap<usize, Vec<(usize, usize)>>,
}

struct ForeignEvent {
    event: SqlSchemaEvent,
    execution: ExecutionState,
    body_chunk_start: Option<(usize, usize)>,
}

impl ForeignEvents {
    pub(super) fn record(
        &mut self,
        statement: &[&TokenWithSpan],
        ordinal: usize,
        procedural_body: bool,
    ) {
        if !procedural_body {
            self.record_change(statement, ExecutionState::Definite, None, || {
                let start = statement[0].span.start;
                (vec![ordinal], (start.line as usize, start.column as usize))
            });
        }
    }

    pub(super) fn record_body(
        &mut self,
        code: &[&TokenWithSpan],
        order: &[usize],
        body: &TokenWithSpan,
        prefix_len: usize,
        execution: ExecutionState,
    ) {
        if let Some(start) = crate::migration::statements::procedural_statement_start(code, true) {
            let statement = &code[start..];
            let chunk_start = body_position(body, prefix_len, code);
            self.record_change(statement, execution, Some(chunk_start), || {
                (order.to_vec(), body_position(body, prefix_len, statement))
            });
        }
    }

    pub(super) fn mark_rollbackable(&mut self, body: usize, mut blocks: Vec<(usize, usize)>) {
        if blocks.is_empty() {
            return;
        }
        blocks.sort_unstable();
        let mut merged: Vec<(usize, usize)> = Vec::new();
        // A handler can roll back earlier statements in its BEGIN block. Nested
        // blocks are covered by the furthest handler that can still undo them.
        for (start, end) in blocks {
            if let Some((_, merged_end)) = merged.last_mut() {
                if start <= *merged_end {
                    *merged_end = (*merged_end).max(end);
                    continue;
                }
            }
            merged.push((start, end));
        }
        self.rollbackable.insert(body, merged);
    }

    fn can_roll_back(&self, order: &[usize]) -> bool {
        let [body, statement, ..] = order else {
            return false;
        };
        self.rollbackable.get(body).is_some_and(|blocks| {
            let at = blocks.partition_point(|&(_, end)| end <= *statement);
            blocks
                .get(at)
                .is_some_and(|&(start, _)| start <= *statement)
        })
    }

    pub(super) fn retain_top_level(&mut self, tokens: &[TokenWithSpan], positions: &OrderIndex) {
        if self.events.is_empty() && self.rollbackable.is_empty() {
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
        self.events.retain(|item| {
            positions
                .get(&item.event.source_order[..1])
                .is_some_and(|start| starts.contains(start))
        });
        self.rollbackable.retain(|body, _| {
            positions
                .get(&[*body])
                .is_some_and(|start| starts.contains(start))
        });
    }

    pub(super) fn project(&self, facts: &mut crate::SqlSchemaFileFacts) {
        let mut body_positions = BTreeSet::new();
        for item in &self.events {
            if let Some(chunk_start) = item.body_chunk_start {
                // Recovery may anchor to either the procedural prefix or its SQL command.
                body_positions.extend([chunk_start, (item.event.line, item.event.position_column)]);
            }
            if item.execution != ExecutionState::Unreachable {
                facts.schema_events.push(item.event.clone());
            }
        }
        // Recovery may preserve an unsupported leaf as a diagnostic. Its
        // position identifies the command already handled by the DO scope.
        for failure in &mut facts.unanalyzable_statements {
            if body_positions.contains(&(failure.line, failure.column)) {
                failure.schema_unanalyzable = false;
            }
        }
        if !self.rollbackable.is_empty() {
            for event in &mut facts.schema_events {
                if let SqlSchemaEventKind::ForeignServer { conditional, .. } = &mut event.kind {
                    *conditional |= self.can_roll_back(&event.source_order);
                }
            }
        }
    }

    // sqlparser has no AST for these server and foreign-data-wrapper changes.
    fn record_change(
        &mut self,
        statement: &[&TokenWithSpan],
        execution: ExecutionState,
        body_chunk_start: Option<(usize, usize)>,
        location: impl FnOnce() -> (Vec<usize>, (usize, usize)),
    ) {
        let Some(change) = crate::parse::foreign_server_schema_change(statement) else {
            return;
        };
        let (order, (line, column)) = location();
        let mut event = SqlSchemaEvent::at(
            line,
            order,
            SqlSchemaEventKind::ForeignServer {
                change,
                conditional: execution == ExecutionState::Conditional,
            },
        );
        event.position_column = column;
        self.events.push(ForeignEvent {
            event,
            execution,
            body_chunk_start,
        });
    }
}
