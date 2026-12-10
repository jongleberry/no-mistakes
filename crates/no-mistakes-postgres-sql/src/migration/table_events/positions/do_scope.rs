use super::super::transactions;
use super::coordinates::{body_position, body_span, do_body};
use super::Positions;
use crate::migration::dynamic::execution::{ExecutionState, Scope};
use crate::schema_state::{SqlSchemaEvent, SqlSchemaEventKind};
use sqlparser::tokenizer::{Token, TokenWithSpan};

impl Positions {
    pub(super) fn record_do_block(&mut self, code: &[&TokenWithSpan], ordinal: usize) {
        let mut found_body = false;
        for at in 0..code.len() {
            let token = code[at];
            let Some((value, prefix_len)) = do_body(code, at) else {
                continue;
            };
            found_body = true;
            let inner = crate::parse::unicode::tokenize_raw_unicode(value);
            let mut scope = Scope::default();
            for (inner_ordinal, stmt) in inner
                .split(|t| matches!(t.token, Token::SemiColon))
                .enumerate()
            {
                let inner_code: Vec<_> = stmt
                    .iter()
                    .filter(|t| !matches!(t.token, Token::Whitespace(_)))
                    .collect();
                let order = vec![ordinal, inner_ordinal];
                match scope.advance_state(&inner_code) {
                    ExecutionState::Definite => {
                        if let Some(marker) =
                            transactions::parse_do_command(&inner_code, order.clone())
                        {
                            if scope.has_unmodeled_jump()
                                && matches!(
                                    marker.command,
                                    transactions::Command::Rollback
                                        | transactions::Command::RollbackAndChain
                                )
                            {
                                // Neither schema replay nor marker projection can
                                // use a rollback that the jump may have bypassed.
                                self.1.insert(order.clone(), false);
                            } else {
                                self.2.push(marker);
                            }
                        }
                    }
                    ExecutionState::Conditional => {
                        self.1.insert(order.clone(), true);
                    }
                    ExecutionState::Unreachable => {
                        self.1.insert(order.clone(), false);
                    }
                }
                if let Some(range) = scope.take_protected_range() {
                    self.4.entry(ordinal).or_default().push(range);
                }
                self.record(&inner_code, &order);
                self.3
                    .insert(order.clone(), body_position(token, prefix_len, &inner_code));
                self.3
                    .push_body_span(body_span(token, prefix_len, &inner_code, order));
            }
            if scope.has_unmodeled_jump() {
                self.5.insert(ordinal);
            }
        }
        // Decoded escape or Unicode bodies use different lexical coordinates.
        if !found_body {
            self.5.insert(ordinal);
        }
    }

    pub(super) fn mark_unproven_schema_creations(&self, events: &mut [SqlSchemaEvent]) {
        if self.4.is_empty() && self.5.is_empty() {
            return;
        }
        for event in events {
            if let SqlSchemaEventKind::CreateSchema { conditional, .. } = &mut event.kind {
                // A handler may catch a failed creation or undo a successful one.
                *conditional |= matches!(event.source_order.as_slice(), [outer, inner, ..]
                    if self.5.contains(outer)
                        || self.4.get(outer).is_some_and(|ranges| ranges.iter().any(|range| range.contains(inner))));
            }
        }
    }
}
