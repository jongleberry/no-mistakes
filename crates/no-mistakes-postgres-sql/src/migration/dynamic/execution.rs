use super::{Token, TokenWithSpan};
use std::collections::BTreeSet;

mod blocks;
pub(super) use blocks::branch_header_end;
use blocks::{starts_sql, Block};
mod rollback;
mod transfers;
pub(super) use rollback::mark_rollbackable;
pub(in crate::migration) use rollback::RollbackableBlocks;
use transfers::SkipTarget;

pub(in crate::migration) use blocks::has_exception_handler;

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
    txn_at: Option<usize>,
    last_commit: Option<usize>,
    closed_commit_loop: bool,
    rollbackable_blocks: Vec<(usize, usize)>,
    // Unconditional RETURN makes the remaining body unreachable; conditional RETURN makes it conditional.
    execution_stopped: bool,
    conditional_return: bool,
    // Depth of an active RETURN inside an IF/CASE/EXCEPTION arm; later arms stay reachable.
    returned_at: Option<usize>,
    // Block depth of an unconditional RAISE EXCEPTION; the rest of that block is
    // unreachable until its EXCEPTION handler (or the block end) is reached.
    raised_at: Option<usize>,
    skipped_until: Option<SkipTarget>,
    jump_targets: BTreeSet<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::migration) enum ExecutionState {
    Definite,
    Conditional,
    Unreachable,
}

pub(super) struct StepState {
    pub(super) was_raised: bool,
    pub(super) branch_stopped: bool,
    pub(super) was_skipped: bool,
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
        self.txn_at = None;
        self.closed_commit_loop = false;
        let was_stopped = self.execution_stopped;
        let mut state = StepState {
            was_raised: self.raised_at.is_some(),
            branch_stopped: self.returned_at.is_some(),
            was_skipped: self.skipped_until.is_some(),
        };
        let mut at = 0;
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
            let skipped =
                was_stopped || state.was_raised || state.branch_stopped || state.was_skipped;
            if !skipped && (unquoted_word(token, "COMMIT") || unquoted_word(token, "ROLLBACK")) {
                if let Some(is_commit) =
                    crate::migration::table_events::is_do_transaction_command(&code[at..])
                {
                    self.mark_begin_executable();
                    if is_commit {
                        self.last_commit = Some(statement);
                    }
                    self.txn_at = Some(at);
                    break;
                }
            }
            if self.stop_at_transfer(&code[at..], skipped) {
                break;
            }
            if !skipped && blocks::procedure_call(&code[at..]) {
                self.txn_at = Some(at);
                self.last_commit = Some(statement);
            }
            if starts_sql(token) {
                if !skipped {
                    self.mark_begin_executable();
                }
                break;
            }
            if !skipped && !non_executable_token(token) {
                self.mark_begin_executable();
            }
            let (next_at, stop) = self.step_block_token(code, at, statement, &mut state);
            if stop {
                break;
            }
            at = next_at;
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
        if was_stopped || state.was_raised || state.branch_stopped || state.was_skipped {
            ExecutionState::Unreachable
        } else if self.conditional_return || !self.unconditional() {
            ExecutionState::Conditional
        } else {
            ExecutionState::Definite
        }
    }
    pub(in crate::migration) fn txn_at(&self) -> Option<usize> {
        self.txn_at
    }

    pub(in crate::migration) fn closed_commit_loop(&self) -> bool {
        self.closed_commit_loop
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

fn non_executable_token(token: &TokenWithSpan) -> bool {
    [
        "BEGIN",
        "DECLARE",
        "END",
        "ELSE",
        "EXCEPTION",
        "LOOP",
        "WHEN",
        "NULL",
    ]
    .into_iter()
    .any(|word| unquoted_word(token, word))
}
