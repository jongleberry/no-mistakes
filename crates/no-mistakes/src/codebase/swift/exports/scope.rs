//! Lexical bindings: a local, parameter or member that shares an export's name is not a use of it.
use super::helpers::text;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

pub(in crate::codebase::swift) fn is_scope(kind: &str) -> bool {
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

/// The names one lexical scope binds, and where each hides an outer name. A conditional binding
/// hides it only after its initializer, so a range is a byte span rather than the whole scope.
#[derive(Default)]
pub(in crate::codebase::swift) struct Scope {
    names: HashMap<String, Vec<(usize, usize)>>,
    /// Identifier nodes that declare a name: they are definitions, never uses of an export.
    defs: HashSet<usize>,
}

impl Scope {
    pub(in crate::codebase::swift) fn hides(&self, name: &str, at: usize) -> bool {
        self.names
            .get(name)
            .is_some_and(|spans| spans.iter().any(|&(from, to)| (from..to).contains(&at)))
    }

    pub(in crate::codebase::swift) fn defines(&self, node: Node<'_>) -> bool {
        self.defs.contains(&node.id())
    }

    fn add(&mut self, name: String, spans: Vec<(usize, usize)>) {
        self.names.entry(name).or_default().extend(spans);
    }
}

const ALL: (usize, usize) = (0, usize::MAX);

/// Names bound directly in `root`'s scope. Swift scopes a binding over its block, so they hoist.
pub(in crate::codebase::swift) fn collect_binders(root: Node<'_>, src: &str) -> Scope {
    let mut out = Scope::default();
    let mut stack = named_children(root);
    while let Some(node) = stack.pop() {
        if node.kind() == "simple_identifier" {
            if let Some((spans, declares)) = binding(node) {
                if declares {
                    out.defs.insert(node.id());
                }
                out.add(clean(text(node, src)), spans);
            }
        }
        if !is_scope(node.kind()) {
            stack.extend(named_children(node));
        } else if node.kind() == "function_declaration" {
            // A nested function binds its own name in the enclosing scope.
            if let Some(name) = node
                .child_by_field_name("name")
                .filter(|n| n.kind() == "simple_identifier")
            {
                out.defs.insert(name.id());
                out.add(clean(text(name, src)), vec![ALL]);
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

/// Where a binding hides its name, and whether the node only declares it. Shorthand `if let x`
/// and `[x]` also read the outer `x`, so they are uses.
fn binding(node: Node<'_>) -> Option<(Vec<(usize, usize)>, bool)> {
    let parent = node.parent()?;
    if matches!(parent.kind(), "parameter" | "lambda_parameter") && is_field(parent, "name", node) {
        return Some((vec![ALL], true));
    }
    if parent.kind() == "capture_list_item" && is_field(parent, "name", node) {
        let value = parent.child_by_field_name("value")?;
        let lambda = ancestor(parent, "lambda_literal")?;
        return Some((vec![(value.end_byte(), lambda.end_byte())], true));
    }
    if !is_field(parent, "bound_identifier", node) {
        return None;
    }
    let mut child = node;
    let mut owner = parent;
    while owner.kind() == "pattern" {
        child = owner;
        owner = owner.parent()?;
    }
    match owner.kind() {
        "if_statement" | "while_statement" | "repeat_while_statement" | "guard_statement" => {
            Some(conditional(child, owner))
        }
        "for_statement" if is_field(owner, "item", child) => {
            let collection = owner.child_by_field_name("collection")?;
            Some((vec![(collection.end_byte(), owner.end_byte())], true))
        }
        _ => Some((vec![ALL], true)),
    }
}

/// `if`/`while` bind in the body, after the initializer; `guard` also after the statement.
fn conditional(child: Node<'_>, owner: Node<'_>) -> (Vec<(usize, usize)>, bool) {
    let init = initializer_end(child);
    let from = init.unwrap_or(child.end_byte());
    let mut cursor = owner.walk();
    let else_at = owner
        .children(&mut cursor)
        .find(|c| c.kind() == "else")
        .map(|c| c.start_byte());
    let end = else_at.unwrap_or(owner.end_byte());
    let mut spans = vec![(from, end)];
    if owner.kind() == "guard_statement" {
        spans.push((owner.end_byte(), usize::MAX));
    }
    (spans, init.is_some())
}

/// End of the expression after this binding's `=`; `None` for shorthand `if let x`.
fn initializer_end(child: Node<'_>) -> Option<usize> {
    let mut sibling = child.next_sibling();
    while let Some(node) = sibling {
        match node.kind() {
            "=" => return node.next_sibling().map(|n| n.end_byte()),
            "," | "{" | "else" => return None,
            _ => sibling = node.next_sibling(),
        }
    }
    None
}

fn ancestor<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    std::iter::successors(node.parent(), |n| n.parent()).find(|n| n.kind() == kind)
}

/// An argument label or an external parameter name: it names no value.
pub(in crate::codebase::swift) fn is_label(node: Node<'_>) -> bool {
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
