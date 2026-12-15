use super::{blocks::Block, unquoted_word, Scope, StepState, Token, TokenWithSpan};

#[derive(Clone, Copy)]
pub(super) struct SkipTarget {
    pub(super) until_depth: usize,
    target_depth: usize,
    pub(super) origin_depth: usize,
    is_continue: bool,
}

impl Scope {
    pub(super) fn enter_handler(&mut self, statement: usize, state: &mut StepState) {
        if let Some((pos, block)) = self
            .blocks
            .iter()
            .enumerate()
            .rev()
            .find(|(_, block)| block.kind == "BEGIN")
        {
            // Transaction control in a protected body cannot commit. Restore
            // the last eligible origin before testing enclosing loop restarts.
            self.last_commit = block.commit_at_entry;
            self.rollbackable_blocks.push((block.statement, statement));
            if self
                .skipped_until
                .is_some_and(|skip| skip.origin_depth > pos)
            {
                self.skipped_until = None;
                state.was_skipped = false;
            }
        }
        if self.raised_at == Some(self.blocks.len()) {
            self.raised_at = None;
            state.was_raised = false;
        }
        if self.returned_at == Some(self.blocks.len()) {
            self.returned_at = None;
            state.branch_stopped = false;
        }
    }

    pub(super) fn restarts_commit_loop(&self, position: usize, block: &Block) -> bool {
        block.kind == "LOOP"
            && self.last_commit.is_some_and(|at| at >= block.statement)
            && (block.has_continue_after_commit
                || !self.skipped_until.is_some_and(|skip| {
                    position < skip.until_depth
                        && (!skip.is_continue || skip.target_depth != position + 1)
                }))
    }
    pub(super) fn stop_at_transfer(&mut self, code: &[&TokenWithSpan], skipped: bool) -> bool {
        let [first, rest @ ..] = code else {
            return false;
        };
        if unquoted_word(first, "RETURN") {
            if !skipped {
                self.return_from_body(rest);
            }
        } else if unquoted_word(first, "RAISE") {
            if !skipped {
                self.mark_begin_executable();
            }
            if !skipped
                && self.unconditional()
                && rest
                    .first()
                    .is_some_and(|next| unquoted_word(next, "EXCEPTION"))
            {
                self.raised_at.get_or_insert(self.blocks.len());
            }
        } else if unquoted_word(first, "EXIT") || unquoted_word(first, "CONTINUE") {
            if !skipped {
                self.transfer_to_block(rest, unquoted_word(first, "CONTINUE"));
            }
        } else {
            return false;
        }
        true
    }

    fn return_from_body(&mut self, rest: &[&TokenWithSpan]) {
        if rest
            .first()
            .is_some_and(|next| unquoted_word(next, "NEXT") || unquoted_word(next, "QUERY"))
        {
            self.mark_begin_executable();
            return;
        }
        if self.unconditional() {
            self.execution_stopped = true;
        } else {
            self.conditional_return = true;
            self.returned_at.get_or_insert(self.blocks.len());
        }
    }

    fn transfer_to_block(&mut self, rest: &[&TokenWithSpan], loop_only: bool) {
        let (label, condition) = jump_target(rest);
        if !condition.is_empty() {
            self.mark_begin_executable();
        }
        let Some(position) = self.blocks.iter().rposition(|block| match &label {
            Some(label) => {
                (!loop_only || block.kind == "LOOP") && block.label.as_ref() == Some(label)
            }
            None => block.kind == "LOOP",
        }) else {
            return;
        };
        if loop_only
            && self
                .last_commit
                .is_some_and(|at| at >= self.blocks[position].statement)
        {
            self.blocks[position].has_continue_after_commit = true;
        }
        let depth = position + 1;
        self.jump_targets.insert(depth);
        // Inside the target, only plain nested blocks guarantee this jump.
        if condition.is_empty()
            && self.blocks[depth..]
                .iter()
                .all(|block| block.kind == "BEGIN")
        {
            let origin_depth = self
                .blocks
                .iter()
                .rposition(|block| block.kind == "BEGIN" && block.has_executable)
                .map_or(0, |pos| pos + 1);
            // An earlier conditional jump to a deeper block can resume first.
            self.skipped_until = self
                .jump_targets
                .last()
                .copied()
                .map(|until_depth| SkipTarget {
                    until_depth,
                    target_depth: depth,
                    origin_depth,
                    is_continue: loop_only,
                });
        }
    }
}

fn jump_target<'a>(rest: &'a [&'a TokenWithSpan]) -> (Option<String>, &'a [&'a TokenWithSpan]) {
    let [first, remaining @ ..] = rest else {
        return (None, rest);
    };
    if !unquoted_word(first, "WHEN") {
        if let Token::Word(label) = &first.token {
            return (
                Some(crate::source::stored_plpgsql_label(
                    &label.value,
                    label.quote_style.is_some(),
                )),
                remaining,
            );
        }
    }
    (None, rest)
}
