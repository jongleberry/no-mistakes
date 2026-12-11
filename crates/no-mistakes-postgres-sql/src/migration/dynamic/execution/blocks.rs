use super::{unquoted_word, Scope, Token, TokenWithSpan};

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

pub(super) struct Block {
    pub(super) kind: &'static str,
    pub(super) label: Option<String>,
    statement: usize,
}

impl Scope {
    pub(super) fn push_block(&mut self, kind: &'static str, statement: usize) {
        let label = match kind {
            "BEGIN" | "LOOP" => self.pending_label.take(),
            _ => None,
        };
        self.blocks.push(Block {
            kind,
            label,
            statement,
        });
    }

    pub(super) fn close_block(&mut self, kind: &str, branch_stopped: &mut bool) {
        let Some(position) = self.blocks.iter().rposition(|block| block.kind == kind) else {
            return;
        };
        self.blocks.truncate(position);
        if self.raised_at.is_some_and(|depth| position < depth) {
            // The containing block's handler can still catch the exception.
            self.raised_at = (position > 0).then_some(position);
            self.execution_stopped = self.raised_at.is_none();
        }
        if self.returned_at.is_some_and(|depth| position < depth) {
            self.returned_at = None;
            *branch_stopped = false;
        }
        if self.skipped_until.is_some_and(|depth| position < depth) {
            self.skipped_until = None;
        }
        if self
            .jump_targets
            .last()
            .is_some_and(|depth| position < *depth)
        {
            drop(self.jump_targets.split_off(&(position + 1)));
        }
    }

    pub(super) fn enter_handler(
        &mut self,
        statement: usize,
        was_raised: &mut bool,
        branch_stopped: &mut bool,
    ) {
        if let Some(block) = self.blocks.iter().rev().find(|block| block.kind == "BEGIN") {
            self.rollbackable_blocks.push((block.statement, statement));
        }
        if self.raised_at == Some(self.blocks.len()) {
            self.raised_at = None;
            *was_raised = false;
        }
        if self.returned_at == Some(self.blocks.len()) {
            self.returned_at = None;
            *branch_stopped = false;
        }
    }
}

pub(super) fn has_closing_label(code: &[&TokenWithSpan]) -> bool {
    let [label] = code else {
        return false;
    };
    if let Token::Word(word) = &label.token {
        return crate::source::plpgsql_label_word(word);
    }
    false
}

pub(super) fn branch_header_end(code: &[&TokenWithSpan], at: usize) -> Option<usize> {
    ["IF", "ELSIF", "ELSEIF", "WHEN"]
        .iter()
        .any(|head| unquoted_word(code[at], head))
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
