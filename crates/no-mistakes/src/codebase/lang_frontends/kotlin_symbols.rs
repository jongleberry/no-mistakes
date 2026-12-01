use super::super::facts::KotlinSymbols;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::{Node, Parser};

#[path = "kotlin_bindings.rs"]
mod bindings;
use bindings::{own_namespace_type, record_binding, Bindings};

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
                if let Some(name) = identifier_child(node, source) {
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
                if node
                    .parent()
                    .is_some_and(|parent| parent.kind() != "source_file") =>
            {
                if let Some(name) = node
                    .child_by_field_name("name")
                    .and_then(|node| text(node, source))
                {
                    record_binding(&mut local_bindings, node, name);
                }
            }
            "parameter" | "variable_declaration" | "class_parameter"
                if node
                    .parent()
                    .is_none_or(|parent| parent.kind() != "function_type_parameters") =>
            {
                if let Some(name) = identifier_child(node, source) {
                    record_binding(&mut local_bindings, node, name);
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
    symbols.type_references.extend(
        types
            .into_iter()
            .filter(|(node, name)| {
                !ancestors(*node).any(|ancestor| {
                    type_parameters
                        .get(&ancestor.id())
                        .is_some_and(|names| names.contains(name))
                })
            })
            .map(|(_, name)| name.to_owned()),
    );
    symbols.calls.extend(
        calls
            .into_iter()
            .filter(|(node, name)| {
                !ancestors(*node).any(|ancestor| {
                    local_bindings
                        .get(&ancestor.id())
                        .and_then(|names| names.get(name))
                        .is_some_and(|from| *from <= node.start_byte())
                })
            })
            .map(|(_, name)| name.to_owned()),
    );
    Some(symbols)
}

fn declarations(root: Node<'_>, source: &str, symbols: &mut KotlinSymbols) -> Option<()> {
    for child in named_children(root) {
        match child.kind() {
            "package_header" => {
                if let Some(namespace) = named_children(child).into_iter().next() {
                    symbols.namespace = qualified_name(namespace, source)?;
                }
            }
            "import" if !has_token(child, "*") => {
                let children = named_children(child);
                if let Some((path, alias)) = children.split_first() {
                    let qualified = qualified_name(*path, source)?;
                    let (namespace, symbol) =
                        qualified.rsplit_once('.').unwrap_or(("", &qualified));
                    let binding = alias
                        .first()
                        .and_then(|node| text(*node, source))
                        .unwrap_or(symbol);
                    symbols.imports.insert(
                        binding.to_owned(),
                        (namespace.to_owned(), symbol.to_owned()),
                    );
                }
            }
            "import" => {
                if let Some(path) = named_children(child).first() {
                    if let Some(namespace) = qualified_name(*path, source) {
                        symbols.star_imports.insert(namespace);
                    }
                }
            }
            "function_declaration" => {
                if let Some(name) = function_name(child, source) {
                    symbols.functions.insert(name.to_owned());
                }
            }
            _ => {}
        }
    }
    Some(())
}

fn function_name<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    let name = node.child_by_field_name("name")?;
    let mut cursor = node.walk();
    let exported = node
        .children(&mut cursor)
        .take_while(|child| child.start_byte() < name.start_byte())
        .all(|child| {
            child.kind() != "."
                && !(child.kind() == "modifiers"
                    && text(child, source).is_some_and(|value| {
                        value.split_whitespace().any(|word| word == "private")
                    }))
        });
    exported.then(|| text(name, source)).flatten()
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
