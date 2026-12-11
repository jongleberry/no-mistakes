use super::{Token, TokenWithSpan};
use std::collections::BTreeSet;

mod blocks;
use blocks::{branch_header_end, has_closing_label, Block};
mod rollback;
mod transfers;
pub(super) use rollback::mark_rollbackable;
pub(in crate::migration) use rollback::RollbackableBlocks;

pub(in crate::migration) fn has_exception_handler(tokens: &[TokenWithSpan]) -> bool {
    let mut code = tokens
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_)))
        .peekable();
    while let Some(token) = code.next() {
        if unquoted_word(token, "EXCEPTION")
            && code.peek().is_some_and(|next| unquoted_word(next, "WHEN"))
        {
            return true;
        }
    }
    false
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "execution/tests.rs"]
mod tests;

/// Keep conditional/loop DDL out of definite live schema history. Policy facts
/// still retain those statements; this tracks control prefixes, not SQL expressions.
#[derive(Default)]
pub(in crate::migration) struct Scope {
    blocks: Vec<Block>,
    pending_label: Option<String>,
    next_statement: usize,
    unmodeled_jump: bool,
    commit_at: Option<usize>,
    rollbackable_blocks: Vec<(usize, usize)>,
    // Unconditional RETURN makes the remaining body unreachable; conditional RETURN makes it conditional.
    execution_stopped: bool,
    conditional_return: bool,
    // Depth of an active RETURN inside an IF/CASE/EXCEPTION arm; later arms stay reachable.
    returned_at: Option<usize>,
    // Block depth of an unconditional RAISE EXCEPTION; the rest of that block is
    // unreachable until its EXCEPTION handler (or the block end) is reached.
    raised_at: Option<usize>,
    skipped_until: Option<usize>,
    jump_targets: BTreeSet<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::migration) enum ExecutionState {
    Definite,
    Conditional,
    Unreachable,
}

impl Scope {
    pub(in crate::migration) fn rollbackable_blocks(self) -> RollbackableBlocks {
        RollbackableBlocks::new(self.rollbackable_blocks)
    }

    pub(in crate::migration) fn is_unconditional(&self) -> bool {
        !self.execution_stopped
            && !self.conditional_return
            && self.returned_at.is_none()
            && self.raised_at.is_none()
            && self.skipped_until.is_none()
            && self.unconditional()
    }

    pub(in crate::migration) fn advance(&mut self, code: &[&TokenWithSpan]) -> bool {
        self.advance_state(code) == ExecutionState::Definite
    }

    pub(in crate::migration) fn advance_state(
        &mut self,
        code: &[&TokenWithSpan],
    ) -> ExecutionState {
        let statement = self.next_statement;
        self.next_statement += 1;
        self.commit_at = None;
        let was_stopped = self.execution_stopped;
        let mut was_raised = self.raised_at.is_some();
        let mut branch_stopped = self.returned_at.is_some();
        let was_skipped = self.skipped_until.is_some();
        let mut at = 0;
        let mut pending_loop = false;
        while let Some(token) = code.get(at) {
            if let Some(label) =
                crate::source::plpgsql_opening_label(code[at..].iter().map(|token| &token.token))
            {
                self.pending_label = Some(crate::source::stored_plpgsql_label(
                    &label.value,
                    label.quote_style.is_some(),
                ));
                at += 3;
                continue;
            }
            if unquoted_word(token, "EXIT") || unquoted_word(token, "CONTINUE") {
                self.unmodeled_jump = true;
            }
            if unquoted_word(token, "COMMIT") {
                self.commit_at = Some(at);
                break;
            }
            let skipped = was_stopped || was_raised || branch_stopped || was_skipped;
            if self.stop_at_transfer(&code[at..], skipped) || starts_sql(token) {
                break;
            }
            if ["ELSE", "ELSIF", "ELSEIF", "WHEN"]
                .into_iter()
                .any(|sibling| unquoted_word(token, sibling))
                && self.returned_at == Some(self.blocks.len())
            {
                self.returned_at = None;
                branch_stopped = false;
            } else if unquoted_word(token, "END") {
                let kind = code
                    .get(at + 1)
                    .and_then(|token| {
                        ["IF", "CASE", "LOOP"]
                            .into_iter()
                            .find(|kind| unquoted_word(token, kind))
                    })
                    .unwrap_or("BEGIN");
                self.close_block(kind, &mut branch_stopped);
                at += usize::from(kind != "BEGIN");
                if (kind == "BEGIN" || kind == "LOOP")
                    && code.get(at + 1..).is_some_and(has_closing_label)
                {
                    break;
                }
            } else if ["FOR", "FOREACH", "WHILE"]
                .iter()
                .any(|head| unquoted_word(token, head))
            {
                self.push_block("LOOP", statement);
                pending_loop = true;
            } else if unquoted_word(token, "LOOP") && pending_loop {
                pending_loop = false;
            } else if let Some(kind) = control(token).filter(|kind| {
                *kind != "EXCEPTION"
                    || code
                        .get(at + 1)
                        .is_some_and(|next| unquoted_word(next, "WHEN"))
            }) {
                if kind == "EXCEPTION" {
                    self.enter_handler(statement, &mut was_raised, &mut branch_stopped);
                }
                self.push_block(kind, statement);
            }
            // The guard can contain assignment-like operators and SQL keywords.
            if ["IF", "ELSIF", "ELSEIF"]
                .iter()
                .any(|head| unquoted_word(token, head))
            {
                let Some(action) =
                    crate::migration::statements::conditional_action(&code[at..], "THEN")
                        .map(|offset| at + offset)
                        .or_else(|| branch_header_end(code, at).map(|end| end + 1))
                else {
                    break;
                };
                at = action;
                continue;
            }
            at = branch_header_end(code, at).unwrap_or(at) + 1;
        }
        if was_stopped || was_raised || branch_stopped || was_skipped {
            ExecutionState::Unreachable
        } else if self.conditional_return || !self.unconditional() {
            ExecutionState::Conditional
        } else {
            ExecutionState::Definite
        }
    }

    pub(in crate::migration) fn commit_at(&self) -> Option<usize> {
        self.commit_at
    }

    pub(in crate::migration) fn has_unmodeled_jump(&self) -> bool {
        self.unmodeled_jump
    }

    fn unconditional(&self) -> bool {
        self.jump_targets.is_empty() && self.blocks.iter().all(|block| block.kind == "BEGIN")
    }
}

fn unquoted_word(token: &TokenWithSpan, expected: &str) -> bool {
    matches!(&token.token, Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(expected))
}

fn control(token: &TokenWithSpan) -> Option<&'static str> {
    ["BEGIN", "IF", "CASE", "LOOP", "EXCEPTION"]
        .into_iter()
        .find(|kind| unquoted_word(token, kind))
}

fn starts_sql(token: &TokenWithSpan) -> bool {
    [
        "CREATE", "ALTER", "DROP", "EXECUTE", "SELECT", "INSERT", "UPDATE", "DELETE", "RETURN",
        "PERFORM", "CALL",
    ]
    .into_iter()
    .any(|kind| unquoted_word(token, kind))
        || matches!(token.token, super::Token::Assignment | super::Token::Eq)
}
