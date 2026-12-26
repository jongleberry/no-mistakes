//! Whether a parsed command definitely runs when its enclosing script runs.

use tree_sitter::Node;

pub(super) fn failure_may_be_tolerated(mut node: Node<'_>) -> bool {
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "negated_command" => return true,
            "list" if before_or_operator(parent, node) => return true,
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

fn before_or_operator(list: Node<'_>, node: Node<'_>) -> bool {
    let mut after = false;
    for child in list.children(&mut list.walk()) {
        if child.id() == node.id() {
            after = true;
        } else if after && child.kind() == "||" {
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
