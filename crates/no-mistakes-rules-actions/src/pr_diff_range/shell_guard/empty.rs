use super::super::exprs::{variable, PULL_REQUEST_READ};
use super::GuardScan;

impl GuardScan<'_> {
    // A direct PR field expands to the empty string on merge_group. Expressions
    // with a fallback or a literal prefix need not be empty.
    pub(super) fn empty_test(&self, idx: usize, then: usize) -> Option<bool> {
        let [_, open, op, var, close] = self.commands[idx].words.as_slice() else {
            return None;
        };
        if then != idx + 1
            || !self.plain_command(idx)
            || open.text != "["
            || close.text != "]"
            || var.quoted_expansion != Some((0, var.text.len()))
        {
            return None;
        }
        let name = variable(&var.text)?;
        let field = self
            .env
            .get(name)?
            .strip_prefix("${{")?
            .strip_suffix("}}")?
            .trim()
            .strip_prefix(PULL_REQUEST_READ)?;
        if self.mutated_all
            || self.mutated_vars.contains(name)
            || field.is_empty()
            || !field
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.'))
        {
            return None;
        }
        match op.text.as_str() {
            "-z" => Some(true),
            "-n" => Some(false),
            _ => None,
        }
    }

    // An exit in a pipeline or an && / || list need not terminate the step.
    pub(super) fn plain_exit(&self, idx: usize, after_then: bool) -> bool {
        let cmd = &self.commands[idx];
        let words = super::control::drop_leading_word(&cmd.words, "then");
        let exit = match words {
            [word] => word.text == "exit",
            [word, status] => word.text == "exit" && status.text.parse::<u8>().is_ok(),
            _ => false,
        };
        exit && (after_then || self.unconditional(idx)) && self.plain_command(idx)
    }

    pub(super) fn unconditional(&self, idx: usize) -> bool {
        // A comment and newline after && or || do not break the list.
        idx == 0 || !self.commands[idx - 1].joins_next
    }

    pub(super) fn plain_command(&self, idx: usize) -> bool {
        let cmd = &self.commands[idx];
        !cmd.pipeline && !cmd.joins_next && !cmd.redirected
    }
}
