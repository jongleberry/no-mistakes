use super::tree::{
    first_executable_line_from_spans, has_named_child_kind, named_children, parse_tree,
    push_node_span_skipping,
};
use std::collections::BTreeSet;
use tree_sitter::Node;

mod initializer;

pub(super) fn first_executable_line(
    source: &str,
    added: &BTreeSet<u32>,
    top_level_code: bool,
) -> Option<Option<u32>> {
    let (tree, spans) = executable_spans(source, top_level_code)?;
    Some(first_executable_line_from_spans(
        source,
        tree.root_node(),
        &spans,
        added,
        is_non_code,
    ))
}

/// Lines that need an LCOV record. llvm-cov maps nothing for a global or static
/// stored property's lazy initializer, so those count only when the file has
/// other code that should have produced a record, or is `main.swift`
/// (`top_level_code`), whose globals run as mapped top-level code.
pub(super) fn executable_spans(
    source: &str,
    top_level_code: bool,
) -> Option<(tree_sitter::Tree, Vec<(u32, u32)>)> {
    let tree = parse_tree(source, tree_sitter_swift::LANGUAGE.into())?;
    let mut spans = Vec::new();
    let mut unmapped = Vec::new();
    let nodes = named_children(tree.root_node());
    collect_nodes(&nodes, source, &mut spans, &mut unmapped);
    if top_level_code || !spans.is_empty() {
        spans.append(&mut unmapped);
        spans.sort_unstable();
    }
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
    let Some(parent) = node.parent() else {
        return false;
    };
    let in_wrapper_position = match parent.kind() {
        "property_declaration" | "function_declaration" | "init_declaration" => true,
        "modifiers" => parent
            .parent()
            .is_some_and(|owner| owner.kind() == "property_declaration"),
        _ => false,
    };
    if !in_wrapper_position {
        return false;
    }
    !children.first().is_some_and(|name| {
        matches!(
            &source[name.start_byte()..name.end_byte()],
            "available" | "inline" | "objc" | "backDeployed"
        )
    })
}

fn collect_nodes(
    nodes: &[Node<'_>],
    source: &str,
    spans: &mut Vec<(u32, u32)>,
    unmapped: &mut Vec<(u32, u32)>,
) {
    for &node in nodes {
        collect_node(node, source, spans, unmapped);
    }
}

fn collect_node(
    node: Node<'_>,
    source: &str,
    spans: &mut Vec<(u32, u32)>,
    unmapped: &mut Vec<(u32, u32)>,
) {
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
                collect_node(body, source, spans, unmapped);
            }
        }
        "class_body" | "enum_class_body" => {
            collect_nodes(&named_children(node), source, spans, unmapped);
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
                let target = if initializer::is_unmapped(node, source) {
                    unmapped
                } else {
                    spans
                };
                push_swift_span(target, node, source);
            } else {
                collect_property_wrapper_calls(node, source, spans);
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

fn collect_property_wrapper_calls(property: Node<'_>, source: &str, spans: &mut Vec<(u32, u32)>) {
    for child in named_children(property).into_iter().flat_map(|node| {
        if node.kind() == "modifiers" {
            named_children(node)
        } else {
            vec![node]
        }
    }) {
        if child.kind() == "attribute" && is_property_wrapper_call(child, source) {
            push_swift_span(spans, child, source);
        }
    }
}

fn push_swift_span(spans: &mut Vec<(u32, u32)>, node: Node<'_>, source: &str) {
    push_node_span_skipping(spans, node, source, is_non_code);
}
