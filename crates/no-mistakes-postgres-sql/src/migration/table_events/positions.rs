use super::super::dynamic::execution::{ExecutionState, Scope};
use super::transactions::{self, Marker};
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::collections::{BTreeMap, VecDeque};

mod coordinates;
use coordinates::{
    body_position, body_span, object_name, start_column, start_line, word, OrderIndex,
};

/// Lexical statement ordinals retain ordering even when lenient ASTs lose spans.
#[derive(Default)]
pub(crate) struct Positions(
    BTreeMap<(String, String), VecDeque<Vec<usize>>>,
    BTreeMap<Vec<usize>, bool>,
    Vec<Marker>,
    OrderIndex,
);

impl Positions {
    pub(crate) fn new(sql: &str) -> Self {
        let mut positions = Self::default();
        let normalized = crate::parse::normalize_copy_data_for_tokens(sql);
        let tokens = crate::parse::unicode::tokenize_raw_unicode(&normalized);
        for (ordinal, statement) in tokens
            .split(|token| matches!(token.token, Token::SemiColon))
            .enumerate()
        {
            let code: Vec<_> = statement
                .iter()
                .filter(|token| !matches!(token.token, Token::Whitespace(_)))
                .collect();
            if let Some(marker) = transactions::parse(&code, vec![ordinal]) {
                positions.2.push(marker);
            }
            positions.record(&code, &[ordinal]);
            let outer_line = start_line(&code);
            positions
                .3
                .insert(vec![ordinal], (outer_line, start_column(&code)));
            if code.first().is_some_and(|token| word(token, "DO")) {
                positions.record_do_block(&code, ordinal);
            }
        }
        positions
    }

    fn record_do_block(&mut self, code: &[&TokenWithSpan], ordinal: usize) {
        for token in code {
            let Token::DollarQuotedString(body) = &token.token else {
                continue;
            };
            let inner = super::super::super::parse::unicode::tokenize_raw_unicode(&body.value);
            let mut scope = Scope::default();
            for (inner_ordinal, stmt) in inner
                .split(|t| matches!(t.token, Token::SemiColon))
                .enumerate()
            {
                let inner_code: Vec<_> = stmt
                    .iter()
                    .filter(|t| !matches!(t.token, Token::Whitespace(_)))
                    .collect();
                match scope.advance_state(&inner_code) {
                    ExecutionState::Definite => {}
                    ExecutionState::Conditional => {
                        self.1.insert(vec![ordinal, inner_ordinal], true);
                    }
                    ExecutionState::Unreachable => {
                        self.1.insert(vec![ordinal, inner_ordinal], false);
                    }
                }
                self.record(&inner_code, &[ordinal, inner_ordinal]);
                self.3.insert(
                    vec![ordinal, inner_ordinal],
                    body_position(token, body, &inner_code),
                );
                self.3.push_body_span(body_span(
                    token,
                    body,
                    &inner_code,
                    vec![ordinal, inner_ordinal],
                ));
            }
        }
    }

    pub(super) fn take(&mut self, kind: &str, table: &str) -> Vec<usize> {
        self.0
            .get_mut(&(kind.to_string(), table.to_string()))
            .and_then(VecDeque::pop_front)
            .unwrap_or_else(|| vec![usize::MAX])
    }

    pub(super) fn line(&self, order: &[usize]) -> usize {
        self.3.get(order).map_or(0, |position| position.0)
    }

    pub(super) fn column(&self, order: &[usize]) -> usize {
        self.3.get(order).map_or(0, |position| position.1)
    }

    pub(in super::super) fn statement_order_at(
        &self,
        line: usize,
        column: usize,
        fallback_ordinal: usize,
    ) -> Vec<usize> {
        self.3
            .find((line, column))
            .unwrap_or_else(|| vec![fallback_ordinal])
    }

    pub(in super::super) fn executed(&self, order: &[usize]) -> bool {
        !self.1.contains_key(order)
    }

    pub(in super::super) fn conditional(&self, order: &[usize]) -> bool {
        self.1.get(order).copied() == Some(true)
    }

    pub(in super::super) fn apply_transaction_projection(
        &self,
        events: &mut Vec<crate::SqlTableSchemaEvent>,
    ) {
        events.sort_by(|l, r| l.source_order().cmp(r.source_order()));
        self.retain_committed(events, |event| event.source_order());
    }

    pub(in super::super) fn apply_schema_event_projection(
        &self,
        events: &mut Vec<crate::schema_state::SqlSchemaEvent>,
    ) {
        events.sort_by(|l, r| {
            l.source_order
                .cmp(&r.source_order)
                .then(l.line.cmp(&r.line))
        });
        self.retain_committed(events, |event| event.source_order.as_slice());
    }

    fn retain_committed<T>(&self, events: &mut Vec<T>, order_of: impl Fn(&T) -> &[usize]) {
        let orders: Vec<&[usize]> = events.iter().map(order_of).collect();
        let retained = transactions::retained_events(&orders, &self.2);
        let mut retained = retained.into_iter();
        events.retain(|_| retained.next().unwrap_or(true));
    }

    fn record(&mut self, tokens: &[&TokenWithSpan], order: &[usize]) {
        for (at, token) in tokens.iter().enumerate() {
            let kind = if word(token, "CREATE") {
                "CREATE"
            } else if word(token, "ALTER") {
                "ALTER"
            } else if word(token, "DROP") {
                "DROP"
            } else {
                continue;
            };
            let mut cursor = at + 1;
            while tokens.get(cursor).is_some_and(|token| {
                ["GLOBAL", "LOCAL", "TEMP", "TEMPORARY", "UNLOGGED"]
                    .iter()
                    .any(|value| word(token, value))
            }) {
                cursor += 1;
            }
            if !tokens.get(cursor).is_some_and(|token| word(token, "TABLE")) {
                continue;
            }
            cursor += 1;
            while tokens.get(cursor).is_some_and(|token| {
                ["IF", "NOT", "EXISTS", "ONLY"]
                    .iter()
                    .any(|value| word(token, value))
            }) {
                cursor += 1;
            }
            loop {
                let (name, next) = object_name(tokens, cursor);
                if name.is_empty() {
                    break;
                }
                self.0
                    .entry((kind.to_string(), name))
                    .or_default()
                    .push_back(order.to_vec());
                cursor = next;
                if kind != "DROP"
                    || !tokens
                        .get(cursor)
                        .is_some_and(|token| matches!(token.token, Token::Comma))
                {
                    break;
                }
                cursor += 1;
            }
        }
    }
}
