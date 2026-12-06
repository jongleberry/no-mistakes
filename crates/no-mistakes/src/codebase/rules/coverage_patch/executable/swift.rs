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
        is_comment,
    ))
}

pub(super) fn executable_spans(source: &str) -> Option<(tree_sitter::Tree, Vec<(u32, u32)>)> {
    let tree = parse_tree(source, tree_sitter_swift::LANGUAGE.into())?;
    let mut spans = Vec::new();
    collect_nodes(&named_children(tree.root_node()), &mut spans);
    Some((tree, spans))
}

fn is_comment(kind: &str) -> bool {
    matches!(kind, "comment" | "multiline_comment")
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
        | "enum_entry"
        | "directive" => {}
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

fn push_swift_span(spans: &mut Vec<(u32, u32)>, node: Node<'_>) {
    push_node_span_skipping(spans, node, "attribute", is_comment);
}
