use super::coordinates::{body_position, body_span, do_body, word};
use super::{transactions, Positions};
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
            let mut scope = Scope::default();
            let mut possible_commit = false;
            for (inner_ordinal, stmt) in inner
                .split(|t| matches!(t.token, Token::SemiColon))
                .enumerate()
            {
                let inner_code: Vec<_> = stmt
                    .iter()
                    .filter(|t| !matches!(t.token, Token::Whitespace(_)))
                    .collect();
                let order = vec![ordinal, inner_ordinal];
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
                            self.record_do_marker(
                                marker,
                                scope.has_unmodeled_jump(),
                                &mut possible_commit,
                            );
                        }
                    }
                    ExecutionState::Conditional => {
                        possible_commit |= scope.commit_at().is_some_and(|at| {
                            transactions::parse_do_command(&inner_code[at..], order.clone())
                                .is_some()
                        });
                        self.1.insert(order.clone(), true);
                    }
                    ExecutionState::Unreachable => {
                        self.1.insert(order.clone(), false);
                    }
                }
                if let Some(range) = scope.take_protected_range() {
                    self.5.entry(ordinal).or_default().push(range);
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
            if project_foreign {
                self.4
                    .mark_rollbackable(ordinal, scope.rollbackable_blocks());
            }
        }
        // Decoded escape or Unicode bodies use different lexical coordinates.
        if !found_body {
            self.6.insert(ordinal);
        }
    }
}
