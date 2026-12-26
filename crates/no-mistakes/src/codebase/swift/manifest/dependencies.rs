use super::names::called;
use super::written::{call_arguments, is_literal};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

/// What the `dependencies` of a target name.
#[derive(Default)]
pub(super) struct Dependencies {
    pub names: Vec<String>,
    pub local: BTreeSet<String>,
    pub products: BTreeMap<String, String>,
    /// Packages of products whose name is not one whole literal.
    pub import_packages: BTreeSet<String>,
}

impl Dependencies {
    /// Reads one item of the list. A name counts only when it is one whole
    /// literal: `"Core" + suffix` does not name `Core`.
    pub(super) fn read(&mut self, item: Node<'_>, source: &str) {
        if let Some(name) = literal(item, source) {
            self.local.insert(name.clone());
            self.names.push(name);
            return;
        }
        if is_computed_text(item) {
            return;
        }
        let callee = called(item);
        // `a ? .target(name: "A") : .target(name: "B")` parses as a call of
        // everything before the last parenthesis.
        let head = callee.and_then(|callee| item.named_child(0).filter(|head| *head != callee));
        if let Some(head) = head {
            self.read(head, source);
        }
        if callee.is_some_and(|callee| self.read_call(callee, item, source)) {
            return;
        }
        let condition = item
            .child_by_field_name("condition")
            .filter(|_| item.kind() == "ternary_expression");
        let mut cursor = item.walk();
        for child in item.named_children(&mut cursor) {
            if ![condition, head].contains(&Some(child)) {
                self.read(child, source);
            }
        }
    }

    /// Whether this is a call of a dependency kind. A product whose package is
    /// not one whole literal is looked up by its name in every local package,
    /// but a target of its own package with that name comes first.
    fn read_call(&mut self, callee: Node<'_>, call: Node<'_>, source: &str) -> bool {
        let Some(arguments) = dependency_arguments(callee, call, source) else {
            return false;
        };
        let value = |wanted| {
            let mut arguments = arguments.iter();
            let (_, value) = arguments.find(|(label, _)| *label == wanted)?;
            literal(*value, source)
        };
        let package = value("package").map(|package| package.to_ascii_lowercase());
        let Some(name) = value("name") else {
            self.import_packages.extend(package);
            return true;
        };
        if !source[callee.byte_range()].ends_with(".product") {
            self.local.insert(name.clone());
        } else if let Some(package) = package {
            self.products.insert(name.clone(), package);
        }
        self.names.push(name);
        true
    }
}

/// Labels and values of `.target(...)`, `.product(...)` or `.byName(...)`.
pub(super) fn dependency_arguments<'t, 's>(
    callee: Node<'t>,
    call: Node<'t>,
    source: &'s str,
) -> Option<Vec<(&'s str, Node<'t>)>> {
    let is_kind = |name: &str| ["target", "product", "byName"].contains(&name);
    call_arguments(callee, call, source, is_kind)
}

fn literal(node: Node<'_>, source: &str) -> Option<String> {
    let text = &source[node.byte_range()];
    is_literal(node, source).then(|| text.trim_matches('"').to_string())
}

/// Whether a literal in this expression can be only a part of a text:
/// `"Core".lowercased()`, `prefix + "Core"`, `"Core\(suffix)"`.
fn is_computed_text(node: Node<'_>) -> bool {
    let is_text = |node: Node<'_>| node.kind() == "line_string_literal";
    match node.kind() {
        "ternary_expression" | "as_expression" => false,
        kind if kind.ends_with("_expression") => {
            node.named_child(0).is_some_and(is_computed_text)
                || node.child_by_field_name("rhs").is_some_and(is_text)
        }
        _ => is_text(node),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
