use super::super::facts::KotlinSymbols;
use std::collections::BTreeSet;
use tree_sitter::{Node, Parser};

pub(super) fn collect(source: &str) -> Option<KotlinSymbols> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_kotlin_ng::LANGUAGE.into())
        .ok()?;
    let tree = parser.parse(source, None)?;
    let root = tree.root_node();
    let mut symbols = KotlinSymbols::default();
    for child in named_children(root) {
        match child.kind() {
            "package_header" => {
                if let Some(namespace) = named_children(child).into_iter().next() {
                    symbols.namespace = qualified_name(namespace, source)?;
                }
            }
            "import" if !has_token(child, "*") => {
                let children = named_children(child);
                if let Some(name) = children
                    .last()
                    .and_then(|child| last_identifier(*child, source))
                {
                    symbols.imported_names.insert(name.to_owned());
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
    let mut local_bindings = BTreeSet::new();
    let mut nodes = vec![root];
    while let Some(node) = nodes.pop() {
        match node.kind() {
            "call_expression" => {
                if let Some(name) = identifier_child(node, source) {
                    symbols.calls.insert(name.to_owned());
                }
            }
            "user_type" if !has_token(node, ".") => {
                if let Some(name) = identifier_child(node, source) {
                    symbols.type_references.insert(name.to_owned());
                }
            }
            "function_declaration" => {
                if let Some(name) = node
                    .child_by_field_name("name")
                    .and_then(|node| text(node, source))
                {
                    local_bindings.insert(name);
                }
            }
            "parameter" | "variable_declaration" | "class_parameter" => {
                if let Some(name) = identifier_child(node, source) {
                    local_bindings.insert(name);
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
    symbols
        .calls
        .retain(|name| !local_bindings.contains(name.as_str()));
    Some(symbols)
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

fn last_identifier<'a>(node: Node<'_>, source: &'a str) -> Option<&'a str> {
    let node = if node.kind() == "qualified_identifier" {
        named_children(node).into_iter().last()?
    } else {
        node
    };
    text(node, source)
}

fn qualified_name(node: Node<'_>, source: &str) -> Option<String> {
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
