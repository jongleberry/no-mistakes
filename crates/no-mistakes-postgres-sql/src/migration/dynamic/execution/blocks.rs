use super::{Scope, Token, TokenWithSpan};

impl Scope {
    pub(super) fn close_block(&mut self, kind: &str, branch_stopped: &mut bool) {
        let Some(position) = self.blocks.iter().rposition(|(entry, _)| *entry == kind) else {
            return;
        };
        self.blocks.truncate(position);
        if self.raised_at.is_some_and(|depth| position < depth) {
            // No handler caught the exception, so later statements never run.
            self.raised_at = None;
            self.execution_stopped = true;
        }
        if self.returned_at.is_some_and(|depth| position < depth) {
            self.returned_at = None;
            *branch_stopped = false;
        }
    }

    pub(super) fn enter_handler(
        &mut self,
        statement: usize,
        was_raised: &mut bool,
        branch_stopped: &mut bool,
    ) {
        if let Some((_, start)) = self.blocks.iter().rev().find(|(kind, _)| *kind == "BEGIN") {
            self.rollbackable_blocks.push((*start, statement));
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
