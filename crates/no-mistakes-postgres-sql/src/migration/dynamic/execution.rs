use super::{Token, TokenWithSpan};

mod blocks;
use blocks::has_closing_label;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "execution/tests.rs"]
mod tests;

/// Keep conditional/loop DDL out of definite live schema history. Policy facts
/// still retain those statements; this tracks control prefixes, not SQL expressions.
#[derive(Default)]
pub(in crate::migration) struct Scope {
    blocks: Vec<(&'static str, usize)>,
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
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::migration) enum ExecutionState {
    Definite,
    Conditional,
    Unreachable,
}

impl Scope {
    pub(in crate::migration) fn rollbackable_blocks(self) -> Vec<(usize, usize)> {
        self.rollbackable_blocks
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
        let mut at = 0;
        let mut pending_loop = false;
        while let Some(token) = code.get(at) {
            if crate::source::plpgsql_opening_label(code[at..].iter().map(|token| &token.token))
                .is_some()
            {
                at += 3;
                continue;
            }
            if unquoted_word(token, "RETURN") {
                let continues = code.get(at + 1).is_some_and(|next| {
                    unquoted_word(next, "NEXT") || unquoted_word(next, "QUERY")
                });
                if !continues {
                    if self.unconditional() {
                        self.execution_stopped = true;
                    } else {
                        self.conditional_return = true;
                        self.returned_at.get_or_insert(self.blocks.len());
                    }
                }
                break;
            }
            if unquoted_word(token, "RAISE") {
                let raises = code
                    .get(at + 1)
                    .is_some_and(|next| unquoted_word(next, "EXCEPTION"));
                if raises && self.unconditional() {
                    self.raised_at.get_or_insert(self.blocks.len());
                }
                break;
            }
            if unquoted_word(token, "EXIT") || unquoted_word(token, "CONTINUE") {
                self.unmodeled_jump = true;
            }
            if unquoted_word(token, "COMMIT") {
                self.commit_at = Some(at);
                break;
            }
            if starts_sql(token) {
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
            } else if unquoted_word(token, "FOR") || unquoted_word(token, "WHILE") {
                self.blocks.push(("LOOP", statement));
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
                self.blocks.push((kind, statement));
            }
            at = branch_header_end(code, at).unwrap_or(at) + 1;
        }
        if was_stopped || was_raised || branch_stopped {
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

    pub(in crate::migration) fn take_protected_range(&self) -> Option<std::ops::Range<usize>> {
        let &(start, end) = self.rollbackable_blocks.last()?;
        (end + 1 == self.next_statement).then_some(start..end)
    }

    fn unconditional(&self) -> bool {
        self.blocks.iter().all(|(kind, _)| *kind == "BEGIN")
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

fn branch_header_end(code: &[&TokenWithSpan], at: usize) -> Option<usize> {
    ["IF", "ELSIF", "ELSEIF", "WHEN"]
        .into_iter()
        .any(|word| unquoted_word(code[at], word))
        .then(|| {
            crate::parse::procedural_boundary::find(
                code.iter()
                    .enumerate()
                    .skip(at + 1)
                    .map(|(at, token)| (at, &token.token)),
                "THEN",
            )
        })
        .flatten()
}
