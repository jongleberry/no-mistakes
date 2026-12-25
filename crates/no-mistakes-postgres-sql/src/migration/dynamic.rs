//! Statically recoverable SQL embedded in executable PL/pgSQL routine bodies.
use sqlparser::tokenizer::{Token, TokenWithSpan};

mod bindings;
pub(super) mod execution;
mod expression;
mod format;
mod literal;
mod remap;
mod routine;
mod unread;
pub(super) use remap::{location_offset, remap_fact_lines, remap_search_path_positions};
use routine::RoutineBody;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Origin {
    pub(super) offset: usize,
    pub(super) line: usize,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct CallRange {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) physical: Option<((usize, usize), (usize, usize))>,
}

#[derive(Clone, Debug)]
pub(crate) struct DynamicSql {
    pub(crate) sql: String,
    pub(crate) line: usize,
    source_lines: Vec<usize>,
    source_bytes: Vec<Origin>,
    anchor_offset: usize,
    pub(super) execution_origin: Option<Origin>,
    pub(super) source_order: Vec<usize>,
    pub(crate) executed: bool,
    pub(crate) concrete: bool,
    pub(super) rollbackable: bool,
    pub(super) direct_server_event: Option<crate::schema_state::SqlSchemaEvent>,
    pub(crate) unreachable: bool,
    pub(crate) stored_routine: bool,
    pub(super) trigger_function: bool,
    pub(super) procedural_control: bool,
    pub(super) handler_free: bool,
    pub(super) starts_in_declarations: bool,
    /// A validated SELECT carried by a cursor or FOR wrapper, not a second wrapper.
    pub(crate) query_payload: bool,
    pub(super) body_start: Option<usize>,
    pub(super) call_range: Option<CallRange>,
    pub(super) clear_outer_wrapper: bool,
}

impl DynamicSql {
    fn anchored(sql: String, line: usize) -> Self {
        let line_count = sql.bytes().filter(|byte| *byte == b'\n').count() + 1;
        Self {
            sql,
            line,
            source_lines: vec![line; line_count],
            source_bytes: Vec::new(),
            anchor_offset: 0,
            execution_origin: None,
            source_order: Vec::new(),
            // A literal is certain until its assignment/execution scope narrows it.
            executed: true,
            concrete: true,
            rollbackable: false,
            direct_server_event: None,
            unreachable: false,
            stored_routine: false,
            trigger_function: false,
            procedural_control: false,
            handler_free: false,
            starts_in_declarations: false,
            query_payload: false,
            body_start: None,
            call_range: None,
            clear_outer_wrapper: false,
        }
    }

    pub(crate) fn source_line(&self, decoded_line: usize) -> usize {
        self.source_lines
            .get(decoded_line.saturating_sub(1))
            .copied()
            .or_else(|| self.source_lines.last().copied())
            .unwrap_or(self.line)
    }

    pub(super) fn source_origin(&self, decoded_offset: usize) -> Origin {
        self.source_bytes
            .get(decoded_offset)
            .or_else(|| self.source_bytes.last())
            .copied()
            .unwrap_or(Origin {
                offset: self.anchor_offset,
                line: self.line,
            })
    }

    pub(super) fn outer_position(&self, sql: &str) -> (usize, usize) {
        remap::position_for_origin(sql, self.source_origin(0))
    }

    pub(crate) fn execution_position(&self, sql: &str) -> (usize, usize) {
        remap::position_for_origin(
            sql,
            self.execution_origin
                .unwrap_or_else(|| self.source_origin(0)),
        )
    }

    pub(super) fn end_position(&self, sql: &str) -> (usize, usize) {
        let end = remap::position_for_origin(sql, self.source_origin(self.sql.len()));
        (end.0, end.1 + 1)
    }
}

pub(crate) fn extract(sql: &str) -> Vec<DynamicSql> {
    expression::extract(sql).0
}

pub(super) fn schema_bodies(sql: &str) -> Vec<DynamicSql> {
    routine::schema_bodies(sql)
}

pub(super) use expression::extract as extract_with_unread;
pub(super) use routine::peeled_schema_bodies;

fn tokenize(sql: &str) -> Vec<TokenWithSpan> {
    super::super::parse::unicode::tokenize_escape_continuations(sql, true)
}

fn statements(tokens: &[TokenWithSpan]) -> Vec<&[TokenWithSpan]> {
    let mut result = Vec::new();
    let mut start = 0;
    for (at, token) in tokens.iter().enumerate() {
        if matches!(token.token, Token::SemiColon) {
            result.push(&tokens[start..at]);
            start = at + 1;
        }
    }
    if start < tokens.len() {
        result.push(&tokens[start..]);
    }
    result
}

fn significant(tokens: &[TokenWithSpan]) -> Vec<&TokenWithSpan> {
    tokens
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_)))
        .collect()
}

fn word(token: &TokenWithSpan, expected: &str) -> bool {
    identifier(token).is_some_and(|value| value.eq_ignore_ascii_case(expected))
}

fn identifier(token: &TokenWithSpan) -> Option<&str> {
    if let Token::Word(word) = &token.token {
        Some(&word.value)
    } else {
        None
    }
}

fn body_origin(body: &RoutineBody, token: &TokenWithSpan) -> Origin {
    location_offset(&body.sql, token.span.start.line, token.span.start.column)
        .and_then(|offset| body.source_bytes.get(offset).copied())
        .unwrap_or(Origin {
            offset: 0,
            line: body.line,
        })
}

fn source_lines(sql: &str, source_bytes: &[Origin], fallback: usize) -> Vec<usize> {
    let mut lines = vec![source_bytes.first().map_or(fallback, |origin| origin.line)];
    for (offset, byte) in sql.bytes().enumerate() {
        if byte == b'\n' {
            lines.push(
                source_bytes
                    .get(offset + 1)
                    .or_else(|| source_bytes.get(offset))
                    .map_or(fallback, |origin| origin.line),
            );
        }
    }
    lines
}

fn plpgsql(tokens: &[&TokenWithSpan]) -> bool {
    tokens
        .windows(2)
        .any(|pair| word(pair[0], "LANGUAGE") && crate::parse::is_plpgsql_language(&pair[1].token))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
