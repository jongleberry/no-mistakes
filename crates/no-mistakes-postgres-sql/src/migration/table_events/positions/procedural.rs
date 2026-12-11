use super::coordinates::{body_position, body_span, do_body, word};
use super::{transactions, CatalogGuard, Positions};
use crate::migration::dynamic::execution::{ExecutionState, Scope};
use sqlparser::tokenizer::{Token, TokenWithSpan};

impl Positions {
    pub(super) fn record_do_block(
        &mut self,
        code: &[&TokenWithSpan],
        ordinal: usize,
        project_foreign: bool,
    ) {
        let project_foreign = project_foreign
            && code.windows(2).all(|pair| {
                !word(pair[0], "LANGUAGE") || crate::parse::is_plpgsql_language(&pair[1].token)
            });
        let mut found_body = false;
        for at in 0..code.len() {
            let token = code[at];
            let Some((value, prefix_len)) = do_body(code, at) else {
                continue;
            };
            found_body = true;
            let inner = crate::parse::unicode::tokenize_raw_unicode(value);
            let handler_free = !inner.iter().any(|token| word(token, "EXCEPTION"));
            if !handler_free {
                self.8.insert(ordinal);
            }
            let mut scope = Scope::default();
            let mut possible_commit = false;
            let guards_allowed = matches!(code, [_, body] if matches!(body.token, Token::DollarQuotedString(_)))
                // Bare catalog columns may resolve to PL/pgSQL variables in a declaration block.
                && handler_free
                && !inner.iter().any(|token| word(token, "DECLARE"));
            let mut chunks = inner
                .split(|t| matches!(t.token, Token::SemiColon))
                .map(|stmt| {
                    stmt.iter()
                        .filter(|t| !matches!(t.token, Token::Whitespace(_)))
                        .collect::<Vec<_>>()
                })
                .enumerate()
                .peekable();
            while let Some((inner_ordinal, inner_code)) = chunks.next() {
                let order = vec![ordinal, inner_ordinal];
                if guards_allowed && scope.is_unconditional() && chunks.peek().is_some_and(|(_, next)| {
                    matches!(next.as_slice(), [end, keyword] if word(end, "END") && word(keyword, "IF"))
                }) {
                    if let Some(guard) = CatalogGuard::parse(&inner_code) {
                        self.7.insert(order.clone(), guard);
                    }
                }
                let execution = scope.advance_state(&inner_code);
                if project_foreign && matches!(token.token, Token::DollarQuotedString(_)) {
                    self.4
                        .record_body(&inner_code, &order, token, prefix_len, execution);
                }
                match execution {
                    ExecutionState::Definite => {
                        if let Some(marker) =
                            transactions::parse_do_command(&inner_code, order.clone())
                        {
                            possible_commit &= marker.is_rollback();
                            if possible_commit {
                                // The order-based pass removes the events this rollback can
                                // certainly undo. A replay rollback would also undo the
                                // earlier events that could already have committed.
                                self.1.insert(order.clone(), false);
                            }
                            self.2.push(marker);
                        }
                    }
                    ExecutionState::Conditional => {
                        let commit = scope.commit_at().and_then(|at| {
                            transactions::parse_do_command(&inner_code[at..], order.clone())
                        });
                        let schema_change = commit.is_none()
                            && transactions::parse_do_command(&inner_code, order.clone()).is_none();
                        if let Some(marker) = commit {
                            possible_commit = true;
                            self.2.push(transactions::Marker {
                                command: transactions::Command::PossibleCommit,
                                ..marker
                            });
                        }
                        self.1.insert(order.clone(), schema_change);
                    }
                    ExecutionState::Unreachable => {
                        self.1.insert(order.clone(), false);
                    }
                }
                self.record(&inner_code, &order);
                self.3
                    .insert(order.clone(), body_position(token, prefix_len, &inner_code));
                self.3
                    .push_body_span(body_span(token, prefix_len, &inner_code, order));
            }
            if scope.has_unmodeled_jump() {
                self.6.insert(ordinal);
            }
            let blocks = scope.rollbackable_blocks();
            if !blocks.is_empty() {
                self.5.insert(ordinal, blocks);
            }
        }
        // Decoded escape or Unicode bodies use different lexical coordinates.
        if !found_body {
            self.6.insert(ordinal);
        }
    }
}
