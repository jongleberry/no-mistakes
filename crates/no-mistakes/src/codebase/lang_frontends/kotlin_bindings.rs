use super::{ancestors, named_children, text};
use std::collections::BTreeMap;
use tree_sitter::Node;

pub(super) type Bindings<'s> = BTreeMap<usize, BTreeMap<&'s str, usize>>;

pub(super) fn is_bound(bindings: &Bindings<'_>, node: Node<'_>, name: &str) -> bool {
    ancestors(node).any(|ancestor| {
        bindings
            .get(&ancestor.id())
            .and_then(|names| names.get(name))
            .is_some_and(|from| *from <= node.start_byte())
    })
}

pub(super) fn own_namespace_type<'a>(
    node: Node<'_>,
    source: &'a str,
    namespace: &str,
) -> Option<&'a str> {
    let components: Vec<_> = named_children(node)
        .into_iter()
        .filter(|child| child.kind() != "type_arguments")
        .map(|child| {
            (child.kind() == "identifier")
                .then(|| text(child, source))
                .flatten()
        })
        .collect::<Option<_>>()?;
    let (name, prefix) = components.split_last()?;
    (!namespace.is_empty() && prefix.join(".") == namespace).then_some(*name)
}

pub(super) fn record_binding<'a>(bindings: &mut Bindings<'a>, node: Node<'_>, name: &'a str) {
    if let Some((scope, from)) = when_subject_scope(node).or_else(|| regular_binding_scope(node)) {
        let entry = bindings
            .entry(scope.id())
            .or_default()
            .entry(name)
            .or_insert(from);
        *entry = (*entry).min(from);
    }
}

fn when_subject_scope(node: Node<'_>) -> Option<(Node<'_>, usize)> {
    let subject = node
        .parent()
        .filter(|parent| parent.kind() == "when_subject")?;
    Some((subject.parent()?, subject.end_byte()))
}

fn regular_binding_scope(node: Node<'_>) -> Option<(Node<'_>, usize)> {
    let scope = ancestors(node).find(|ancestor| {
        matches!(
            ancestor.kind(),
            "source_file"
                | "function_declaration"
                | "block"
                | "class_body"
                | "enum_class_body"
                | "class_declaration"
                | "lambda_literal"
                | "for_statement"
                | "catch_block"
        )
    })?;
    let scope = if scope.kind() == "block" {
        scope
            .parent()
            .filter(|parent| parent.kind() == "do_while_statement")
            .unwrap_or(scope)
    } else {
        scope
    };
    let from = match scope.kind() {
        "source_file" | "class_body" | "enum_class_body" => 0,
        "catch_block" => node.end_byte(),
        "for_statement" => named_children(scope)
            .last()
            .map_or(node.start_byte(), |body| body.start_byte()),
        _ => ancestors(node)
            .take_while(|ancestor| ancestor.id() != scope.id())
            .find(|ancestor| ancestor.kind() == "property_declaration")
            .map_or(node.start_byte(), |property| property.end_byte()),
    };
    Some((scope, from))
}
