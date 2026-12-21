//! Lexical bindings: a local, parameter or member that shares an export's name is not a use of it.
use super::helpers::text;
use std::collections::HashSet;
use tree_sitter::Node;

pub(super) fn is_scope(kind: &str) -> bool {
    matches!(
        kind,
        "statements"
            | "function_declaration"
            | "init_declaration"
            | "lambda_literal"
            | "for_statement"
            | "if_statement"
            | "while_statement"
            | "repeat_while_statement"
            | "catch_block"
            | "switch_entry"
            | "class_body"
            | "computed_property"
    )
}

/// Names bound directly in `root`'s scope. Swift scopes a binding over its block, so they hoist.
pub(super) fn collect_binders(root: Node<'_>, src: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut stack = named_children(root);
    while let Some(node) = stack.pop() {
        if node.kind() == "simple_identifier" && is_binder(node) {
            out.insert(clean(text(node, src)));
        }
        if !is_scope(node.kind()) {
            stack.extend(named_children(node));
        } else if node.kind() == "function_declaration" {
            // A nested function binds its own name in the enclosing scope.
            if let Some(name) = node
                .child_by_field_name("name")
                .filter(|n| n.kind() == "simple_identifier")
            {
                out.insert(clean(text(name, src)));
            }
        }
    }
    out
}

fn named_children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    let children = node.named_children(&mut cursor).collect();
    children
}

fn is_field(parent: Node<'_>, field: &str, node: Node<'_>) -> bool {
    parent
        .child_by_field_name(field)
        .is_some_and(|n| n.id() == node.id())
}

fn is_binder(node: Node<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    is_field(parent, "bound_identifier", node)
        || (matches!(
            parent.kind(),
            "parameter" | "lambda_parameter" | "capture_list_item"
        ) && is_field(parent, "name", node))
}

/// An argument label or an external parameter name: it names no value.
pub(super) fn is_label(node: Node<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    parent.kind() == "value_argument_label"
        || (matches!(parent.kind(), "parameter" | "lambda_parameter")
            && is_field(parent, "external_name", node))
}

fn clean(raw: &str) -> String {
    raw.trim().trim_matches('`').to_owned()
}
