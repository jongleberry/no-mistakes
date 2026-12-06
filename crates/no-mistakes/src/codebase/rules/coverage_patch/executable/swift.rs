use super::tree::{
    first_executable_line_from_spans, has_named_child_kind, named_children, parse_tree,
    push_node_span_skipping,
};
use std::collections::BTreeSet;
use tree_sitter::Node;

pub(super) fn first_executable_line(source: &str, added: &BTreeSet<u32>) -> Option<Option<u32>> {
    let (tree, spans) = executable_spans(source)?;
    Some(first_executable_line_from_spans(
        source,
        tree.root_node(),
        &spans,
        added,
        is_non_code,
    ))
}

pub(super) fn executable_spans(source: &str) -> Option<(tree_sitter::Tree, Vec<(u32, u32)>)> {
    let tree = parse_tree(source, tree_sitter_swift::LANGUAGE.into())?;
    let mut spans = Vec::new();
    collect_nodes(&named_children(tree.root_node()), source, &mut spans);
    Some((tree, spans))
}

fn is_non_code(node: Node<'_>, source: &str) -> bool {
    match node.kind() {
        "comment" | "multiline_comment" => true,
        "attribute" => !is_property_wrapper_call(node, source),
        _ => false,
    }
}

fn is_property_wrapper_call(node: Node<'_>, source: &str) -> bool {
    let children = named_children(node);
    if !children.iter().any(|child| child.kind() != "user_type") {
        return false;
    }
    let Some(owner) = attribute_owner(node) else {
        return false;
    };
    if owner.kind() != "property_declaration" {
        return false;
    }
    !children.first().is_some_and(|name| {
        matches!(
            &source[name.start_byte()..name.end_byte()],
            "available" | "inline" | "objc" | "backDeployed"
        )
    })
}

fn attribute_owner(mut node: Node<'_>) -> Option<Node<'_>> {
    while let Some(parent) = node.parent() {
        if parent.kind() != "modifiers" {
            return Some(parent);
        }
        node = parent;
    }
    None
}

fn collect_nodes(nodes: &[Node<'_>], source: &str, spans: &mut Vec<(u32, u32)>) {
    for &node in nodes {
        collect_node(node, source, spans);
    }
}

fn collect_node(node: Node<'_>, source: &str, spans: &mut Vec<(u32, u32)>) {
    match node.kind() {
        "comment"
        | "multiline_comment"
        | "import_declaration"
        | "typealias_declaration"
        | "associatedtype_declaration"
        | "operator_declaration"
        | "precedence_group_declaration"
        | "protocol_declaration"
        | "directive" => {}
        "enum_entry" => collect_enum_defaults(node, source, spans),
        "class_declaration" => {
            if let Some(body) = node.child_by_field_name("body") {
                collect_node(body, source, spans);
            }
        }
        "class_body" | "enum_class_body" => {
            collect_nodes(&named_children(node), source, spans);
        }
        "function_declaration" | "init_declaration" | "deinit_declaration" => {
            if node.child_by_field_name("body").is_some() {
                push_swift_span(spans, node, source);
            }
        }
        "property_declaration" => {
            if node.child_by_field_name("value").is_some()
                || node.child_by_field_name("computed_value").is_some()
                || has_named_child_kind(node, "willset_didset_block")
            {
                push_swift_span(spans, node, source);
            }
        }
        "subscript_declaration" => {
            if has_named_child_kind(node, "computed_property") {
                push_swift_span(spans, node, source);
            }
        }
        _ => push_swift_span(spans, node, source),
    }
}

fn collect_enum_defaults(entry: Node<'_>, source: &str, spans: &mut Vec<(u32, u32)>) {
    for child in named_children(entry) {
        if child.kind() != "enum_type_parameters" {
            continue;
        }
        let mut cursor = child.walk();
        let mut in_default = false;
        for token in child.children(&mut cursor) {
            if token.kind() == "=" {
                in_default = true;
            } else if matches!(token.kind(), "," | ")") {
                in_default = false;
            } else if in_default && token.is_named() && !token.is_extra() {
                push_swift_span(spans, token, source);
            }
        }
    }
}

fn push_swift_span(spans: &mut Vec<(u32, u32)>, node: Node<'_>, source: &str) {
    push_node_span_skipping(spans, node, source, is_non_code);
}
