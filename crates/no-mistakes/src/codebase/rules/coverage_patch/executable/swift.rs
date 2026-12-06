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
    collect_nodes(&named_children(tree.root_node()), &mut spans);
    Some((tree, spans))
}

fn is_non_code(node: Node<'_>) -> bool {
    match node.kind() {
        "comment" | "multiline_comment" => true,
        // Preserve attributes with arguments (e.g. local property wrapper calls
        // like `@Clamped(max: loadLimit())`) as executable while skipping metadata
        // attributes such as `@discardableResult` and `@Sendable`.
        "attribute" => named_children(node)
            .into_iter()
            .all(|child| child.kind() == "user_type"),
        _ => false,
    }
}

fn collect_nodes(nodes: &[Node<'_>], spans: &mut Vec<(u32, u32)>) {
    for &node in nodes {
        collect_node(node, spans);
    }
}

fn collect_node(node: Node<'_>, spans: &mut Vec<(u32, u32)>) {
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
        "enum_entry" => collect_enum_defaults(node, spans),
        "class_declaration" => {
            if let Some(body) = node.child_by_field_name("body") {
                collect_node(body, spans);
            }
        }
        "class_body" | "enum_class_body" => {
            collect_nodes(&named_children(node), spans);
        }
        "function_declaration" | "init_declaration" | "deinit_declaration" => {
            if node.child_by_field_name("body").is_some() {
                push_swift_span(spans, node);
            }
        }
        "property_declaration" => {
            if node.child_by_field_name("value").is_some()
                || node.child_by_field_name("computed_value").is_some()
                || has_named_child_kind(node, "willset_didset_block")
            {
                push_swift_span(spans, node);
            }
        }
        "subscript_declaration" => {
            if has_named_child_kind(node, "computed_property") {
                push_swift_span(spans, node);
            }
        }
        _ => push_swift_span(spans, node),
    }
}

fn collect_enum_defaults(entry: Node<'_>, spans: &mut Vec<(u32, u32)>) {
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
                push_swift_span(spans, token);
            }
        }
    }
}

fn push_swift_span(spans: &mut Vec<(u32, u32)>, node: Node<'_>) {
    push_node_span_skipping(spans, node, is_non_code);
}
