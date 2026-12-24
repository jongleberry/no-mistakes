//! Whether a shell word expands a variable that holds a secret where the
//! command runs.

mod bare;

use super::super::env_bindings::EnvBindings;
use super::super::expr_values::passes_secret;
use super::super::flag_value::is_test_value;
use super::super::options::CompiledOptions;
use std::collections::BTreeMap;
use tree_sitter::Node;

pub(in super::super) struct ShellVariables<'a, 't> {
    pub(in super::super) script: &'a str,
    pub(in super::super) assignments: &'a [Node<'t>],
    pub(in super::super) command: Node<'t>,
    pub(in super::super) env: &'a EnvBindings,
    pub(in super::super) options: &'a CompiledOptions,
}

/// Every `name=value` of a script, in source order. A prefix such as
/// `A=1 cmd` sets the variable for that command only, after its words expand.
pub(in super::super) fn assignments(root: Node<'_>) -> Vec<Node<'_>> {
    let mut found = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "variable_assignment"
            && node
                .parent()
                .is_some_and(|parent| parent.kind() != "command")
        {
            found.push(node);
        }
        stack.extend(node.children(&mut node.walk()));
    }
    found.sort_by_key(Node::start_byte);
    found
}

impl ShellVariables<'_, '_> {
    /// The first variable `word` expands that holds a secret. Single quotes,
    /// `\$`, lengths and command output expand none.
    pub(in super::super) fn secret_in(&self, word: Node<'_>) -> Option<String> {
        let mut names = Vec::new();
        expansions(word, self.script, &mut names);
        if names.is_empty() {
            return None;
        }
        let assigned = self.assigned();
        names
            .into_iter()
            .find(|name| self.holds(name, &assigned))
            .map(str::to_owned)
    }

    /// What the assignments before the command leave in each variable.
    fn assigned(&self) -> BTreeMap<&str, bool> {
        let mut assigned = BTreeMap::new();
        for node in self.assignments {
            if node.end_byte() > self.command.start_byte() {
                continue;
            }
            self.assign(*node, &mut assigned);
        }
        assigned
    }

    fn carries_secret(&self, value: Node<'_>, assigned: &BTreeMap<&str, bool>) -> bool {
        let mut names = Vec::new();
        expansions(value, self.script, &mut names);
        names.iter().any(|name| self.holds(name, assigned)) || {
            let text = outside_substitutions(value, self.script);
            passes_secret(&text, self.options)
                || self.env.secret_reference(&text, self.options).is_some()
        }
    }

    fn holds(&self, name: &str, assigned: &BTreeMap<&str, bool>) -> bool {
        assigned
            .get(name)
            .copied()
            .unwrap_or_else(|| self.env.holds_secret(name, self.options))
    }

    fn assign<'s>(&'s self, node: Node<'_>, assigned: &mut BTreeMap<&'s str, bool>) {
        let (Some(name), Some(value)) = (
            node.child_by_field_name("name"),
            node.child_by_field_name("value"),
        ) else {
            return;
        };
        let name = &self.script[name.byte_range()];
        let text = &self.script[value.byte_range()];
        // A variable listed in `secretNames` stays one when the shell computes
        // its value.
        if self.carries_secret(value, assigned)
            || (self.options.matches_secret_name(name)
                && !is_literal(value, text)
                && !is_test_value(text))
        {
            assigned.insert(name, true);
        } else if runs_before(node, self.command) {
            assigned.insert(name, false);
        }
    }
}

/// An assignment replaces the value only when the command cannot run without
/// it: it sits in the command's block or in one around it. `+=` keeps it.
fn runs_before(assignment: Node<'_>, command: Node<'_>) -> bool {
    if assignment.child(1).is_some_and(|op| op.kind() == "+=") {
        return false;
    }
    let mut block = assignment.parent();
    if block
        .is_some_and(|node| matches!(node.kind(), "declaration_command" | "variable_assignments"))
    {
        block = block.and_then(|node| node.parent());
    }
    let Some(block) = block else {
        return false;
    };
    // The other branches of an `if` run without its first one.
    std::iter::successors(Some(command), Node::parent)
        .find(|node| {
            node.parent()
                .is_some_and(|parent| parent.id() == block.id())
        })
        .is_some_and(|branch| !matches!(branch.kind(), "elif_clause" | "else_clause"))
}

fn is_literal(value: Node<'_>, text: &str) -> bool {
    let computed = matches!(
        value.kind(),
        "simple_expansion" | "expansion" | "command_substitution" | "arithmetic_expansion"
    );
    !computed
        && !text.contains("${{")
        && value
            .children(&mut value.walk())
            .all(|child| is_literal(child, ""))
}

/// The text of `value` with command and process substitutions blanked: a
/// secret used inside one is an input, not the value.
fn outside_substitutions(value: Node<'_>, script: &str) -> String {
    let start = value.start_byte();
    let mut text = script[value.byte_range()].as_bytes().to_vec();
    let mut stack = vec![value];
    while let Some(node) = stack.pop() {
        if matches!(node.kind(), "command_substitution" | "process_substitution") {
            text[node.start_byte() - start..node.end_byte() - start].fill(b' ');
        } else {
            stack.extend(node.children(&mut node.walk()));
        }
    }
    // Whole nodes are blanked, so no character is cut in two.
    String::from_utf8_lossy(&text).into_owned()
}

fn expansions<'a>(node: Node<'_>, script: &'a str, names: &mut Vec<&'a str>) {
    match node.kind() {
        "raw_string" | "command_substitution" | "process_substitution" => return,
        "simple_expansion" => {
            names.extend(variable_name(node, script).map(|(name, _)| name));
            return;
        }
        "expansion" => {
            let raw = &script[node.byte_range()];
            if raw.starts_with("${#") || raw.starts_with("${!") {
                return;
            }
            if let Some((name, end)) = variable_name(node, script) {
                // `${NAME:+word}` yields the word, not the value.
                let rest = script[end..node.end_byte()].trim_start_matches(':');
                if !rest.starts_with('+') {
                    names.push(name);
                }
            }
        }
        _ => {}
    }
    for child in node.named_children(&mut node.walk()) {
        if child.kind() != "variable_name" {
            expansions(child, script, names);
        }
    }
}

fn variable_name<'a>(node: Node<'_>, script: &'a str) -> Option<(&'a str, usize)> {
    let name = node
        .named_children(&mut node.walk())
        .find(|child| matches!(child.kind(), "variable_name" | "subscript"))?;
    let name = if name.kind() == "subscript" {
        name.child_by_field_name("name")?
    } else {
        name
    };
    Some((&script[name.byte_range()], name.end_byte()))
}
