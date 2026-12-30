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
    let owner = parent.parent();
    if !has_token(node, ".") {
        if let Some(class) = owner.and_then(|n| name(n, source)) {
            let params = named_children(node)
                .into_iter()
                .find(|n| n.kind() == "function_value_parameters");
            let count = params.map(|params| {
                named_children(params)
                    .iter()
                    .filter(|n| n.kind() == "parameter")
                    .count()
            });
            symbols
                .members
                .insert((class.to_owned(), label.to_owned(), count));
        }
        return;
    }
    if named_children(node).iter().any(|n| {
        n.kind() == "modifiers" && super::declaration_facts::has_private_modifier(*n, source)
    }) {
        return;
    }
    let mut scope = symbols.namespace.clone();
    if let Some(owner) = owner {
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

fn receiver_type<'s>(node: Node<'_>, source: &'s str) -> Option<&'s str> {
    if node.kind() == "call_expression" {
        return super::identifier_child(node, source);
    }
    if node.kind() != "identifier" {
        return None;
    }
    let label = text(node, source);
    for scope in ancestors(node) {
        match scope.kind() {
            "function_declaration" | "class_declaration" => {
                for params in named_children(scope).into_iter().filter(|n| {
                    matches!(
                        n.kind(),
                        "function_value_parameters" | "primary_constructor"
                    )
                }) {
                    for param in named_children(params).into_iter().flat_map(|n| {
                        if n.kind() == "class_parameters" {
                            named_children(n)
                        } else {
                            vec![n]
                        }
                    }) {
                        if identifier(param, source) == Some(label) {
                            return annotated_type(param, source);
                        }
                    }
                }
            }
            "block" => {
                for prop in named_children(scope).into_iter().rev().filter(|n| {
                    n.end_byte() <= node.start_byte() && n.kind() == "property_declaration"
                }) {
                    if property_name(prop, source) == Some(label) {
                        return named_children(prop)
                            .into_iter()
                            .find_map(|n| match n.kind() {
                                "variable_declaration" => annotated_type(n, source),
                                "call_expression" => super::identifier_child(n, source),
                                _ => None,
                            });
                    }
                }
            }
            _ => {}
        }
    }
    None
}

fn annotated_type<'s>(param: Node<'_>, source: &'s str) -> Option<&'s str> {
    named_children(param)
        .into_iter()
        .find_map(|n| match n.kind() {
            "user_type" => identifier(n, source),
            "nullable_type" => annotated_type(n, source),
            _ => None,
        })
}

pub(super) fn access(node: Node<'_>, source: &str, symbols: &mut KotlinSymbols) {
    let parts = named_children(node);
    if let [receiver, member, ..] = parts.as_slice() {
        if member.kind() == "identifier" {
            let arity = if node.kind() == "infix_expression" {
                Some(1)
            } else {
                node.parent()
                    .filter(|parent| {
                        parent.kind() == "call_expression" && parent.named_child(0) == Some(node)
                    })
                    .map(|call| {
                        named_children(call)
                            .into_iter()
                            .map(|n| match n.kind() {
                                "value_arguments" => named_children(n).len(),
                                "annotated_lambda" => 1,
                                _ => 0,
                            })
                            .sum()
                    })
            };
            symbols.accesses.insert((
                text(*member, source).to_owned(),
                receiver_type(*receiver, source).map(str::to_owned),
                arity,
            ));
        }
    }
}
