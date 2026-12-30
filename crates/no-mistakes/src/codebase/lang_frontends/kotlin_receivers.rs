use super::{ancestors, has_token, named_children, text, KotlinSymbols};
use tree_sitter::Node;

fn name<'s>(node: Node<'_>, source: &'s str) -> Option<&'s str> {
    node.child_by_field_name("name").map(|id| text(id, source))
}

fn property_name<'s>(node: Node<'_>, source: &'s str) -> Option<&'s str> {
    let variable = named_children(node)
        .into_iter()
        .find(|n| n.kind() == "variable_declaration")?;
    identifier(variable, source)
}

fn identifier<'s>(node: Node<'_>, source: &'s str) -> Option<&'s str> {
    named_children(node)
        .into_iter()
        .find(|n| n.kind() == "identifier")
        .map(|n| text(n, source))
}

pub(super) fn declaration(node: Node<'_>, source: &str, symbols: &mut KotlinSymbols) {
    let Some(parent) = node.parent() else { return };
    if !matches!(parent.kind(), "source_file" | "class_body") {
        return;
    }
    let Some(label) = name(node, source).or_else(|| property_name(node, source)) else {
        return;
    };
    if !has_token(node, ".") {
        return;
    }
    if named_children(node).iter().any(|n| {
        n.kind() == "modifiers" && super::declaration_facts::has_private_modifier(*n, source)
    }) {
        return;
    }
    let mut scope = symbols.namespace.clone();
    if let Some(owner) = parent.parent() {
        if !matches!(owner.kind(), "object_declaration" | "companion_object") {
            return;
        }
        let mut names = ancestors(node)
            .filter(|n| {
                matches!(
                    n.kind(),
                    "object_declaration" | "companion_object" | "class_declaration"
                )
            })
            .map(|n| name(n, source).unwrap_or("Companion"))
            .collect::<Vec<_>>();
        while let Some(part) = names.pop() {
            if !scope.is_empty() {
                scope.push('.');
            }
            scope.push_str(part);
        }
    }
    symbols.extensions.insert((scope, label.to_owned()));
}

pub(super) fn access(node: Node<'_>, source: &str, symbols: &mut KotlinSymbols) {
    if let [_, member, ..] = named_children(node).as_slice() {
        if member.kind() == "identifier" {
            symbols.accesses.insert(text(*member, source).to_owned());
        }
    }
}
