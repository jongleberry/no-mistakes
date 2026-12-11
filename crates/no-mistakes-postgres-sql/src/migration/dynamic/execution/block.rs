use super::{control, Scope, TokenWithSpan};

impl Scope {
    pub(super) fn close_block(&mut self, next: Option<&TokenWithSpan>, at: &mut usize) -> bool {
        let kind = next.and_then(control).unwrap_or("BEGIN");
        *at += usize::from(kind != "BEGIN");
        let Some(position) = self.blocks.iter().rposition(|block| block.kind == kind) else {
            return false;
        };
        self.blocks.truncate(position);
        if self.raised_at.is_some_and(|depth| position < depth) {
            // No handler caught the exception, so later statements never run.
            self.raised_at = None;
            self.execution_stopped = true;
        }
        if self.returned_at.is_some_and(|depth| position < depth) {
            self.returned_at = None;
            return true;
        }
        false
    }
}
