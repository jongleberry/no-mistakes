use super::{ancestors, named_children, text};
use std::collections::BTreeMap;
use tree_sitter::Node;

pub(super) type Bindings<'s> = BTreeMap<usize, BTreeMap<&'s str, usize>>;

pub(super) fn is_bound(bindings: &Bindings<'_>, node: Node<'_>, name: &str) -> bool {
    ancestors(node).any(|scope| is_bound_at(bindings, scope, node, name))
}

fn is_bound_at(bindings: &Bindings<'_>, scope: Node<'_>, node: Node<'_>, name: &str) -> bool {
    bindings
        .get(&scope.id())
        .and_then(|names| names.get(name))
        .is_some_and(|from| *from <= node.start_byte())
}

pub(super) fn is_bound_during_initialization(
    bindings: &Bindings<'_>,
    node: Node<'_>,
    name: &str,
) -> bool {
    !bindings.is_empty()
        && ancestors(node)
            .scan(node, |child, parent| {
                Some((std::mem::replace(child, parent), parent))
            })
            .filter_map(|(child, parent)| initialization_owner(child, parent))
            .any(|scope| is_bound_at(bindings, scope, node, name))
}

fn initialization_owner<'tree>(child: Node<'tree>, parent: Node<'tree>) -> Option<Node<'tree>> {
    match parent.kind() {
        "primary_constructor" | "delegation_specifiers" => parent.parent(),
        "anonymous_initializer" => class_body_owner(parent),
        "property_declaration"
            if child.kind() == "property_delegate"
                || std::iter::successors(child.prev_sibling(), |node| node.prev_sibling())
                    .find(|node| !node.is_extra())
                    .is_some_and(|node| node.kind() == "=") =>
        {
            class_body_owner(parent)
        }
        _ => None,
    }
}

fn class_body_owner(member: Node<'_>) -> Option<Node<'_>> {
    member
        .parent()
        .filter(|body| matches!(body.kind(), "class_body" | "enum_class_body"))?
        .parent()
}

pub(super) fn own_namespace_type<'a>(
    node: Node<'_>,
    source: &'a str,
    namespace: &str,
) -> Option<&'a str> {
    let components: Vec<_> = named_children(node)
        .into_iter()
        .filter(|child| !matches!(child.kind(), "type_arguments" | "type_modifiers"))
        .collect();
    let names: Vec<_> = components
        .iter()
        .map(|child| text(*child, source))
        .collect();
    names
        .split_last()
        .filter(|_| components.iter().all(|child| child.kind() == "identifier"))
        .filter(|(_, prefix)| !namespace.is_empty() && prefix.join(".") == namespace)
        .map(|(name, _)| *name)
}

pub(super) fn unqualified_type_name<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    named_children(node)
        .into_iter()
        .find(|child| child.kind() != "type_modifiers")
        .filter(|name| name.kind() == "identifier")
        .map(|name| text(name, source))
}

pub(super) fn record_binding<'a>(bindings: &mut Bindings<'a>, node: Node<'_>, name: &'a str) {
    for (scope, from) in when_subject_scope(node)
        .or_else(|| regular_binding_scope(node))
        .into_iter()
    {
        record_at(bindings, scope, name, from);
    }
}

pub(super) fn record_primary_parameter<'a>(
    bindings: &mut Bindings<'a>,
    node: Node<'_>,
    name: &'a str,
) {
    for owner in ancestors(node)
        .find(|ancestor| ancestor.kind() == "class_declaration")
        .into_iter()
    {
        record_at(bindings, owner, name, node.end_byte());
    }
}

fn record_at<'a>(bindings: &mut Bindings<'a>, scope: Node<'_>, name: &'a str, from: usize) {
    let entry = bindings
        .entry(scope.id())
        .or_default()
        .entry(name)
        .or_insert(from);
    *entry = (*entry).min(from);
}

fn when_subject_scope(node: Node<'_>) -> Option<(Node<'_>, usize)> {
    node.parent()
        .filter(|parent| parent.kind() == "when_subject")
        .and_then(|subject| subject.parent().map(|scope| (scope, subject.end_byte())))
}

fn regular_binding_scope(node: Node<'_>) -> Option<(Node<'_>, usize)> {
    ancestors(node)
        .find(|ancestor| {
            matches!(
                ancestor.kind(),
                "source_file"
                    | "function_declaration"
                    | "block"
                    | "class_body"
                    | "enum_class_body"
                    | "class_declaration"
                    | "lambda_literal"
                    | "anonymous_function"
                    | "secondary_constructor"
                    | "setter"
                    | "for_statement"
                    | "catch_block"
            )
        })
        .map(|scope| {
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
            (scope, from)
        })
}
