use super::{Walker, Word};
use crate::download_integrity::words::{is_assignment, Command, Redirect};
use std::collections::HashSet;
use tree_sitter::Node;

fn command_name(words: &[Word]) -> Option<&Word> {
    words
        .iter()
        .find(|word| !word.header && !is_assignment(&word.text))
}

pub(super) fn conditional(mut node: Node<'_>) -> bool {
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "function_definition" => break,
            "case_item" | "do_group" | "elif_clause" | "else_clause" => return true,
            // Only the right operand of && or || can be skipped.
            "list" if parent.named_child(0) != Some(node) => return true,
            "if_statement"
                if !parent
                    .children_by_field_name("condition", &mut parent.walk())
                    .any(|child| child == node) =>
            {
                return true
            }
            _ => node = parent,
        }
    }
    false
}

fn unresolved(name: &Word) -> bool {
    let expanded = name.expansion_may_split
        || name.quoted_expansion.is_some()
        || !name.parameter_expansions.is_empty()
        || name.text.contains("${{");
    // A slash inside a parameter expansion need not survive expansion.
    expanded
        && name.text.match_indices('/').all(|(at, _)| {
            name.parameter_expansions
                .iter()
                .chain(&name.quoted_expansion)
                .any(|&(start, len)| (start..start + len).contains(&at))
        })
}

pub(super) struct Function<'a> {
    name: &'a str,
    end: usize,
    visible_until: usize,
    conditional: bool,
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
                    conditional: conditional(node),
                    calls: Vec::new(),
                };
                // A subshell body can end at exactly the definition's end.
                if body.kind() != "subshell" {
                    for (index, command) in self.commands.iter().enumerate().skip(first) {
                        if command.shell_end == Some(end) {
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
        for command in &mut self.commands {
            if !command.restores_stdout && command_name(&command.words).is_some_and(unresolved) {
                command.redirects_shell = Redirect::Possible;
            }
            command.redirects_shell = command.redirects_shell.conditional(command.conditional);
        }
        if self.functions.is_empty() {
            return;
        }
        let mut installed = Vec::new();
        let mut effects = Vec::with_capacity(self.commands.len());
        for (index, command) in self.commands.iter().enumerate() {
            effects.push(self.effect(index, command, &mut installed));
        }
        for (command, effect) in self.commands.iter_mut().zip(effects) {
            command.redirects_shell = effect;
        }
    }

    // Resolve wrappers at invocation, including helpers declared later.
    // Keep the original commands intact until every summary has been read.
    fn effect(&self, index: usize, caller: &Command, installed: &mut Vec<Binding>) -> Redirect {
        let at = caller.anchor;
        let mut effect = Redirect::None;
        let mut pending = vec![(index, false, false)];
        let mut seen = HashSet::new();
        while let Some((call, uncertain, local)) = pending.pop() {
            let command = &self.commands[call];
            let uncertain = uncertain || command.conditional;
            let local = local || command.restores_stdout;
            let Some(name) = command_name(&command.words) else {
                continue;
            };
            if !local {
                effect = effect.max(command.redirects_shell.conditional(uncertain));
            }
            let mut choices = self
                .functions
                .iter()
                .enumerate()
                .filter(|(_, f)| f.end <= at && at < f.visible_until && f.name == name.text)
                .map(|(id, f)| Binding {
                    id,
                    start: f.end,
                    until: f.visible_until,
                    conditional: f.conditional,
                })
                .chain(
                    installed
                        .iter()
                        .copied()
                        .filter(|b| at < b.until && self.functions[b.id].name == name.text),
                )
                .collect::<Vec<_>>();
            choices.sort_by_key(|b| b.start);
            let mut ambiguous = uncertain;
            for binding in choices.into_iter().rev() {
                ambiguous |= binding.conditional;
                let function = &self.functions[binding.id];
                if seen.insert((binding.id, ambiguous, local)) {
                    // Bash installs nested definitions in the invoking shell.
                    for (id, nested) in self.functions.iter().enumerate() {
                        if nested.visible_until == function.end && nested.end < function.end {
                            installed.push(Binding {
                                id,
                                start: at,
                                until: caller.shell_end.unwrap_or(usize::MAX),
                                conditional: ambiguous || nested.conditional,
                            });
                        }
                    }
                    pending.extend(function.calls.iter().rev().map(|&i| (i, ambiguous, local)));
                }
                if !binding.conditional {
                    break;
                }
            }
        }
        effect
    }
}

#[derive(Clone, Copy)]
struct Binding {
    id: usize,
    start: usize,
    until: usize,
    conditional: bool,
}
