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
            if let Some(shape) = super::member_shapes::declaration(node, source, symbols) {
                symbols
                    .members
                    .insert((class.to_owned(), label.to_owned(), shape));
            }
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

fn receiver_type<'s>(node: Node<'_>, source: &'s str, safe: bool) -> Option<&'s str> {
    if node.kind() == "call_expression" {
        return super::identifier_child(node, source);
    }
    if node.kind() != "identifier" {
        return None;
    }
    let label = text(node, source);
    for scope in ancestors(node) {
        match scope.kind() {
            "function_declaration" | "class_declaration" | "anonymous_function" => {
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
                            return annotated_type(param, source, safe);
                        }
                    }
                }
            }
            "for_statement" if shadows(scope, label, source) => return None,
            "block" | "lambda_literal" => {
                if scope.kind() == "lambda_literal"
                    && (label == "it" || shadows(scope, label, source))
                {
                    return None;
                }
                for prop in named_children(scope).into_iter().rev().filter(|n| {
                    n.end_byte() <= node.start_byte() && n.kind() == "property_declaration"
                }) {
                    if property_name(prop, source) == Some(label) {
                        let parts = named_children(prop);
                        let variable = parts.iter().find(|n| n.kind() == "variable_declaration")?;
                        if has_token(*variable, ":") {
                            return annotated_type(*variable, source, safe);
                        }
                        return parts
                            .into_iter()
                            .find(|n| n.kind() == "call_expression")
                            .and_then(|n| super::identifier_child(n, source));
                    }
                }
            }
            _ => {}
        }
    }
    None
}

fn shadows(scope: Node<'_>, label: &str, source: &str) -> bool {
    named_children(scope)
        .into_iter()
        .any(|child| match child.kind() {
            "lambda_parameters" | "multi_variable_declaration" => shadows(child, label, source),
            "variable_declaration" => identifier(child, source) == Some(label),
            _ => false,
        })
}

fn annotated_type<'s>(param: Node<'_>, source: &'s str, safe: bool) -> Option<&'s str> {
    named_children(param)
        .into_iter()
        .find_map(|n| match n.kind() {
            "user_type" if !has_token(n, ".") => identifier(n, source),
            "nullable_type" if safe => annotated_type(n, source, false),
            _ => None,
        })
}

pub(super) fn access(node: Node<'_>, source: &str, symbols: &mut KotlinSymbols) {
    let parts = named_children(node);
    if let [receiver, member, ..] = parts.as_slice() {
        if member.kind() == "identifier" {
            symbols.accesses.insert((
                text(*member, source).to_owned(),
                receiver_type(*receiver, source, has_token(node, "?.")).map(str::to_owned),
                super::member_shapes::access(node, source),
            ));
        }
    }
}
