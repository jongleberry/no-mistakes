use super::{Walker, Word};
use crate::download_integrity::words::is_assignment;
use std::collections::HashSet;
use tree_sitter::Node;

pub(super) fn exec_only(words: &[Word]) -> bool {
    matches!(words, [word] if word.text == "exec")
}

fn command_name(words: &[Word]) -> Option<&Word> {
    words
        .iter()
        .find(|word| !word.header && !is_assignment(&word.text))
}

// An expanded command name can invoke a shell function even when its
// definition came from outside the step. Keep the response in scope.
pub(super) fn unresolved_call(words: &[Word]) -> bool {
    command_name(words).is_some_and(|name| {
        name.expansion_may_split
            || name.quoted_expansion.is_some()
            || !name.parameter_expansions.is_empty()
            || name.text.contains("${{")
    })
}

pub(super) struct Function<'a> {
    name: &'a str,
    end: usize,
    visible_until: usize,
    redirects: bool,
    calls: Vec<usize>,
}

impl Walker<'_> {
    pub(super) fn walk_function(
        &mut self,
        node: Node<'_>,
        pipeline: bool,
        outgoing: bool,
        outer: Option<usize>,
    ) {
        // A definition does not execute its body. Anchor an isolated scope
        // while still inspecting the scripts named inside the function.
        if self.scoped {
            self.push_command(node, Vec::new(), false, false, false);
        }
        if let Some(body) = node.child_by_field_name("body") {
            let first = self.commands.len();
            self.walk(body, self.scoped && pipeline, self.scoped && outgoing);
            if let Some(name) = node.child_by_field_name("name") {
                let end = self.char_offset(node.end_byte());
                let mut function = Function {
                    name: &self.script[name.byte_range()],
                    end,
                    visible_until: if pipeline {
                        end
                    } else {
                        outer.unwrap_or(usize::MAX)
                    },
                    redirects: false,
                    calls: Vec::new(),
                };
                // A subshell body can end at exactly the definition's end.
                if body.kind() != "subshell" {
                    for (index, command) in self.commands.iter().enumerate().skip(first) {
                        if command.shell_end == Some(end) {
                            function.redirects |= command.redirects_shell;
                            function.calls.push(index);
                        }
                    }
                }
                self.functions.push(function);
            }
            // The caller can capture, pipe or redirect a function's stdout.
            for command in &mut self.commands[first..] {
                command.redirected_output = true;
            }
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if matches!(
                child.kind(),
                "file_redirect" | "herestring_redirect" | "heredoc_redirect"
            ) {
                self.walk_nested(child);
            }
        }
    }

    pub(super) fn apply_functions(&mut self) {
        if !self.functions.iter().any(|function| function.redirects) {
            return;
        }
        for index in 0..self.commands.len() {
            if self.call_redirects(index) {
                self.commands[index].redirects_shell = true;
            }
        }
    }

    // Resolve wrappers against definitions visible at invocation, including
    // helpers declared after the wrapper. Visit recursive functions only once.
    fn call_redirects(&self, index: usize) -> bool {
        let at = self.commands[index].anchor;
        let mut pending = vec![index];
        let mut seen = HashSet::new();
        while let Some(call) = pending.pop() {
            let Some(name) = command_name(&self.commands[call].words) else {
                continue;
            };
            if let Some(function) = self.functions.iter().rev().find(|function| {
                function.end <= at && at < function.visible_until && function.name == name.text
            }) {
                if function.redirects {
                    return true;
                }
                if seen.insert(function.end) {
                    pending.extend_from_slice(&function.calls);
                }
            }
        }
        false
    }
}
