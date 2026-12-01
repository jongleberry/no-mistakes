use super::super::facts::KotlinSymbols;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

#[path = "kotlin_bindings.rs"]
mod bindings;
#[path = "kotlin_declarations.rs"]
mod declaration_facts;
use bindings::{
    is_bound, is_bound_during_initialization, own_namespace_type, record_binding,
    record_primary_parameter, unqualified_type_name, Bindings,
};
use declaration_facts::{binds_in_lexical_scope, declarations};

pub(super) fn collect(source: &str) -> Option<KotlinSymbols> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_kotlin_ng::LANGUAGE.into())
        .ok()?;
    let tree = parser.parse(source, None)?;
    let root = tree.root_node();
    let mut symbols = KotlinSymbols::default();
    declarations(root, source, &mut symbols)?;
    let mut local_bindings: Bindings = BTreeMap::new();
    let mut classifier_bindings: Bindings = BTreeMap::new();
    let mut primary_parameters: Bindings = BTreeMap::new();
    let mut calls = Vec::new();
    let mut types = Vec::new();
    let mut type_parameters: BTreeMap<usize, BTreeSet<&str>> = BTreeMap::new();
    let mut nodes = vec![root];
    while let Some(node) = nodes.pop() {
        match node.kind() {
            "call_expression" => {
                if let Some(name) = identifier_child(node, source) {
                    calls.push((node, name));
                }
            }
            "callable_reference"
                if text(node, source).is_some_and(|value| value.starts_with("::")) =>
            {
                if let Some(name) = identifier_child(node, source) {
                    calls.push((node, name));
                }
            }
            "user_type" if !has_token(node, ".") => {
                if let Some(name) = unqualified_type_name(node, source) {
                    types.push((node, name));
                }
            }
            "user_type" => {
                if let Some(name) = own_namespace_type(node, source, &symbols.namespace) {
                    types.push((node, name));
                }
            }
            "navigation_expression" => {
                if let Some(name) = identifier_child(node, source)
                    .filter(|name| name.starts_with(char::is_uppercase))
                {
                    types.push((node, name));
                }
            }
            "type_parameter" => {
                if let (Some(name), Some(owner)) = (
                    identifier_child(node, source),
                    ancestors(node).find(|ancestor| {
                        matches!(
                            ancestor.kind(),
                            "function_declaration" | "class_declaration"
                        )
                    }),
                ) {
                    type_parameters.entry(owner.id()).or_default().insert(name);
                }
            }
            "function_declaration" | "class_declaration"
                if binds_in_lexical_scope(node, source) =>
            {
                if let Some(name) = node
                    .child_by_field_name("name")
                    .and_then(|node| text(node, source))
                {
                    record_binding(&mut local_bindings, node, name);
                    if node.kind() == "class_declaration" {
                        record_binding(&mut classifier_bindings, node, name);
                    }
                }
            }
            "catch_block" | "setter" => {
                if let Some((parameter, name)) = named_children(node)
                    .into_iter()
                    .find(|child| child.kind() == "identifier")
                    .and_then(|child| text(child, source).map(|name| (child, name)))
                {
                    record_binding(&mut local_bindings, parameter, name);
                }
            }
            "parameter" | "variable_declaration" | "class_parameter"
                if node
                    .parent()
                    .is_none_or(|parent| parent.kind() != "function_type_parameters") =>
            {
                if let Some(name) = named_children(node)
                    .into_iter()
                    .find(|child| child.kind() == "identifier")
                    .and_then(|child| text(child, source))
                {
                    if node.kind() == "class_parameter"
                        && !has_token(node, "val")
                        && !has_token(node, "var")
                    {
                        record_primary_parameter(&mut primary_parameters, node, name);
                    } else {
                        record_binding(&mut local_bindings, node, name);
                    }
                }
            }
            _ => {}
        }
        let mut cursor = node.walk();
        nodes.extend(
            node.named_children(&mut cursor)
                .filter(|child| !child.is_extra()),
        );
    }
    let value_is_bound = |node, name: &str| {
        is_bound(&local_bindings, node, name)
            || is_bound_during_initialization(&primary_parameters, node, name)
    };
    symbols.type_references.extend(
        types
            .into_iter()
            .filter(|(node, name)| {
                let receiver_is_bound =
                    node.kind() == "navigation_expression" && value_is_bound(*node, name);
                let qualified = node.kind() == "user_type" && has_token(*node, ".");
                let classifier_is_bound = !qualified
                    && (is_bound(&classifier_bindings, *node, name)
                        || ancestors(*node).any(|ancestor| {
                            type_parameters
                                .get(&ancestor.id())
                                .is_some_and(|names| names.contains(name))
                        }));
                !receiver_is_bound && !classifier_is_bound
            })
            .map(|(_, name)| name.to_owned()),
    );
    symbols.calls.extend(
        calls
            .into_iter()
            .filter(|(node, name)| !value_is_bound(*node, name))
            .map(|(_, name)| name.to_owned()),
    );
    Some(symbols)
}

fn identifier_child<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    let child = named_children(node).into_iter().next()?;
    (child.kind() == "identifier")
        .then(|| text(child, source))
        .flatten()
}

fn ancestors(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    std::iter::successors(node.parent(), |ancestor| ancestor.parent())
}

fn qualified_name(node: Node<'_>, source: &str) -> Option<String> {
    if node.kind() == "identifier" {
        return text(node, source).map(str::to_owned);
    }
    let components: Option<Vec<_>> = named_children(node)
        .into_iter()
        .map(|child| text(child, source))
        .collect();
    Some(components?.join("."))
}

fn text<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    source.get(node.byte_range())
}

fn named_children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .filter(|child| !child.is_extra())
        .collect()
}

fn has_token(node: Node<'_>, kind: &str) -> bool {
    let mut cursor = node.walk();
    let found = node.children(&mut cursor).any(|child| child.kind() == kind);
    found
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "kotlin_symbols_tests.rs"]
mod tests;
