//! Builtins that run text of their own.

use super::resolve::Run;
use super::{scan_at, Hit, MAX_NESTED_DEPTH};

impl Run<'_, '_> {
    /// Builtins are quiet, except the ones that run text this pass must read.
    pub(super) fn builtin(&self, index: usize, name: &str, hits: &mut Vec<Hit>) {
        let args = (index + 1)..self.words.words.len();
        match name {
            "eval" => self.excusable(index, "`eval` runs text that cannot be checked", hits),
            "source" | "." => self.excusable(
                index,
                "the commands in the sourced file are not checked",
                hits,
            ),
            "mapfile" | "readarray" | "compgen" | "complete"
                if args.clone().any(|arg| {
                    self.words
                        .text(arg)
                        .is_some_and(|text| text.starts_with("-C"))
                }) =>
            {
                self.excusable(index, "its `-C` command cannot be checked", hits);
            }
            "trap" => self.trap(index, hits),
            _ => {}
        }
    }

    /// `trap 'action' SIGNAL` runs the action later, outside any wrapper.
    fn trap(&self, index: usize, hits: &mut Vec<Hit>) {
        let mut action = index + 1;
        while matches!(self.words.text(action), Some("--")) {
            action += 1;
        }
        // `trap -p`, `trap - INT` and `trap SIGNAL` register nothing.
        if action + 1 >= self.words.words.len()
            || self
                .words
                .text(action)
                .is_some_and(|text| text.starts_with('-'))
        {
            return;
        }
        let word = &self.words.words[action];
        if self.words.dynamic[action] || self.script.depth >= MAX_NESTED_DEPTH {
            self.excusable(index, "its action cannot be read", hits);
            return;
        }
        // The action runs later, so a function defined further down is there.
        if self.script.functions.always_defines(word.text.trim()) {
            return;
        }
        scan_at(
            &word.text,
            self.script.wrapper,
            self.script.functions.available_at(self.node),
            word.line - 1,
            self.script.depth + 1,
            hits,
        );
    }
}
