//! Whether a parsed command definitely runs when its enclosing script runs.

use std::ops::Range;
use tree_sitter::Node;

pub(super) fn failure_may_be_tolerated(mut node: Node<'_>) -> bool {
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "negated_command" => return true,
            "list" if before_short_circuit_operator(parent, node) => return true,
            _ => {}
        }
        node = parent;
    }
    false
}

pub(super) fn definitely_runs(mut node: Node<'_>) -> bool {
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "program"
            | "redirected_statement"
            | "pipeline"
            | "subshell"
            | "command_substitution"
            | "process_substitution"
            | "negated_command"
            | "compound_statement" => {}
            "list" if after_shell_operator(parent, node) => return false,
            "list" => {}
            "if_statement"
            | "elif_clause"
            | "else_clause"
            | "case_statement"
            | "case_item"
            | "for_statement"
            | "c_style_for_statement"
            | "while_statement"
            | "do_group"
            | "function_definition" => return false,
            _ => {}
        }
        node = parent;
    }
    true
}

/// Whether the shell starts a command without waiting for it before the next
/// command. `&` is a terminator sibling of the statement it backgrounds.
pub(super) fn backgrounded(mut node: Node<'_>) -> bool {
    loop {
        if node
            .next_sibling()
            .is_some_and(|sibling| sibling.kind() == "&")
        {
            return true;
        }
        let Some(parent) = node.parent() else {
            return false;
        };
        node = parent;
    }
}

/// Simple command ranges whose success is required before this command in a
/// chain made only of `&&` operators. Other boolean operators and compound
/// commands do not prove that a particular earlier command succeeded.
pub(super) fn and_dependencies(mut node: Node<'_>) -> Vec<Range<usize>> {
    while let Some(parent) = node.parent() {
        if parent.kind() == "list" {
            return simple_and_dependencies(parent, node);
        }
        node = parent;
    }
    Vec::new()
}

fn simple_and_dependencies(list: Node<'_>, node: Node<'_>) -> Vec<Range<usize>> {
    let mut operators = 0;
    let mut ranges = Vec::new();
    for child in list.children(&mut list.walk()) {
        if child.id() == node.id() {
            break;
        }
        match child.kind() {
            "&&" => operators += 1,
            "||" => return Vec::new(),
            "command" => ranges.push(child.byte_range()),
            "redirected_statement" => {
                if let Some(command) = child
                    .named_children(&mut child.walk())
                    .find(|child| child.kind() == "command")
                {
                    ranges.push(command.byte_range());
                }
            }
            _ => {}
        }
    }
    if operators > 0 {
        ranges
    } else {
        Vec::new()
    }
}

fn before_short_circuit_operator(list: Node<'_>, node: Node<'_>) -> bool {
    let mut after = false;
    for child in list.children(&mut list.walk()) {
        if child.id() == node.id() {
            after = true;
        } else if after && matches!(child.kind(), "&&" | "||") {
            return true;
        }
    }
    false
}

fn after_shell_operator(list: Node<'_>, node: Node<'_>) -> bool {
    for child in list.children(&mut list.walk()) {
        if child.id() == node.id() {
            return false;
        }
        if matches!(child.kind(), "&&" | "||") {
            return true;
        }
    }
    false
}

// The stage itself bounds writes to shell options. Sibling stages share
// the end of a pipeline but run in different processes.
pub(super) fn isolated(node: Node<'_>, parent: Node<'_>) -> bool {
    parent.kind() == "pipeline"
        || matches!(node.kind(), "command_substitution" | "process_substitution")
        || node
            .next_sibling()
            .is_some_and(|sibling| sibling.kind() == "&")
}
