use super::{ancestors, children, text};
use std::collections::BTreeMap;
use tree_sitter::Node;

pub(super) type Bindings<'s> = BTreeMap<usize, BTreeMap<&'s str, usize>>;

pub(super) fn bind<'s>(bindings: &mut Bindings<'s>, scope: Node<'_>, name: &'s str, from: usize) {
    let entry = bindings
        .entry(scope.id())
        .or_default()
        .entry(name)
        .or_insert(from);
    *entry = (*entry).min(from);
}

pub(super) fn bind_identifiers<'s>(
    bindings: &mut Bindings<'s>,
    scope: Node<'_>,
    left: Node<'_>,
    source: &'s str,
    from: usize,
) {
    for name in children(left)
        .filter(|node| node.kind() == "identifier")
        .map(|node| text(node, source))
    {
        bind(bindings, scope, name, from);
    }
}

pub(super) fn declares_range_variables(node: Node<'_>) -> bool {
    let mut cursor = node.walk();
    let declares = node.children(&mut cursor).any(|child| child.kind() == ":=");
    declares
}

pub(super) fn binding_start(node: Node<'_>, scope: Node<'_>) -> usize {
    match node.kind() {
        "var_spec" | "const_spec" => node.end_byte(),
        "type_parameter_declaration" => scope
            .child_by_field_name("name")
            .map_or(node.start_byte(), |name| name.end_byte()),
        "parameter_declaration" | "variadic_parameter_declaration" => ancestors(node)
            .find(|owner| {
                matches!(
                    owner.kind(),
                    "function_declaration" | "method_declaration" | "func_literal"
                )
            })
            .and_then(|owner| owner.child_by_field_name("body"))
            .map_or(node.start_byte(), |body| body.start_byte()),
        _ => node.start_byte(),
    }
}

pub(super) fn is_signature_only_parameter(node: Node<'_>) -> bool {
    node.parent()
        .and_then(|list| list.parent())
        .is_some_and(|owner| matches!(owner.kind(), "function_type" | "method_elem"))
}

pub(super) fn receiver_type_parameters(method: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    receiver_type_arguments(method)
        .into_iter()
        .flat_map(children)
        .filter_map(|argument| {
            let mut parts = children(argument);
            parts
                .next()
                .filter(|name| name.kind() == "type_identifier" && parts.next().is_none())
        })
}

fn receiver_type_arguments(method: Node<'_>) -> Option<Node<'_>> {
    method
        .child_by_field_name("receiver")
        .and_then(|receiver| children(receiver).next())
        .and_then(|parameter| parameter.child_by_field_name("type"))
        .and_then(|receiver_type| {
            if receiver_type.kind() == "pointer_type" {
                children(receiver_type).next()
            } else {
                Some(receiver_type)
            }
        })
        .and_then(|receiver_type| receiver_type.child_by_field_name("type_arguments"))
}

pub(super) fn local_go_scope(node: Node<'_>) -> Option<Node<'_>> {
    ancestors(node).find(|ancestor| {
        (node.kind() == "type_parameter_declaration"
            && matches!(ancestor.kind(), "type_spec" | "type_alias"))
            || matches!(
                ancestor.kind(),
                "block"
                    | "function_declaration"
                    | "method_declaration"
                    | "func_literal"
                    | "if_statement"
                    | "for_statement"
                    | "expression_switch_statement"
                    | "type_switch_statement"
                    | "expression_case"
                    | "default_case"
                    | "type_case"
                    | "communication_case"
            )
    })
}
