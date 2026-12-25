//! The words of one command, including those written after a redirect.
//!
//! `tree-sitter-bash` reads every word that follows a redirect operator as part
//! of that redirect. Bash gives the operator one word and passes the rest to
//! the command, so they are collected back here.

use tree_sitter::Node;

/// Command name and arguments of `command`, in source order. Redirects and
/// their operands are left out.
pub(crate) fn command_words(command: Node<'_>) -> Vec<Node<'_>> {
    let mut words = Vec::new();
    for child in command.named_children(&mut command.walk()) {
        match child.kind() {
            "file_redirect" | "heredoc_redirect" => redirect_words(child, &mut words),
            "variable_assignment" | "herestring_redirect" | "comment" => {}
            _ => words.push(child),
        }
    }
    // A redirect after a list or pipeline belongs to its last command.
    let mut current = command;
    while let Some(parent) = current.parent() {
        match parent.kind() {
            "redirected_statement" if parent.child_by_field_name("body") == Some(current) => {
                for redirect in parent.children_by_field_name("redirect", &mut parent.walk()) {
                    redirect_words(redirect, &mut words);
                }
            }
            "list" | "pipeline" if last_named_child(parent) == Some(current) => {}
            "negated_command" => {}
            _ => break,
        }
        current = parent;
    }
    words.sort_by_key(Node::start_byte);
    words
}

fn redirect_words<'tree>(redirect: Node<'tree>, words: &mut Vec<Node<'tree>>) {
    match redirect.kind() {
        "file_redirect" => after_operand(redirect, words),
        "heredoc_redirect" => {
            words.extend(redirect.children_by_field_name("argument", &mut redirect.walk()));
            for nested in redirect.children_by_field_name("redirect", &mut redirect.walk()) {
                redirect_words(nested, words);
            }
        }
        _ => {}
    }
}

/// The destinations of a file redirect that follow its operand. `>&-` and
/// `<&-` close a descriptor and take none.
fn after_operand<'tree>(redirect: Node<'tree>, words: &mut Vec<Node<'tree>>) {
    let closes = redirect
        .children(&mut redirect.walk())
        .any(|child| matches!(child.kind(), ">&-" | "<&-"));
    let mut end = None;
    for (index, destination) in redirect
        .children_by_field_name("destination", &mut redirect.walk())
        .enumerate()
    {
        // A destination that touches the one before it is part of that word.
        let separate = end != Some(destination.start_byte());
        if (closes || index > 0) && separate {
            words.push(destination);
        }
        end = Some(destination.end_byte());
    }
}

fn last_named_child(node: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = node.walk();
    let last = node
        .named_children(&mut cursor)
        .filter(|child| child.kind() != "comment")
        .last();
    last
}
