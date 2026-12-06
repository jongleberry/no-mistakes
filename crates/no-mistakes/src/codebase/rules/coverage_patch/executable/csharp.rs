use super::tree::{
    first_executable_line_from_spans, named_children, parse_tree, push_node_span_skipping,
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
    let tree = parse_tree(source, tree_sitter_c_sharp::LANGUAGE.into())?;
    let mut spans = Vec::new();
    collect_nodes(&named_children(tree.root_node()), source, &mut spans);
    Some((tree, spans))
}

fn is_comment(kind: &str) -> bool {
    kind == "comment"
}

fn collect_nodes(nodes: &[Node<'_>], source: &str, spans: &mut Vec<(u32, u32)>) {
    for &node in nodes {
        collect_node(node, source, spans);
    }
}

fn collect_node(node: Node<'_>, source: &str, spans: &mut Vec<(u32, u32)>) {
    match node.kind() {
        "comment"
        | "using_directive"
        | "extern_alias_directive"
        | "global_attribute"
        | "attribute_list"
        | "shebang_directive"
        | "file_scoped_namespace_declaration"
        | "enum_declaration"
        | "delegate_declaration"
        | "empty_statement"
        | "preproc_define"
        | "preproc_undef"
        | "preproc_nullable"
        | "preproc_pragma"
        | "preproc_region"
        | "preproc_endregion"
        | "preproc_line"
        | "preproc_error"
        | "preproc_warning"
        | "ignored_directive" => {}
        "namespace_declaration"
        | "class_declaration"
        | "struct_declaration"
        | "interface_declaration"
        | "record_declaration"
        | "extension_declaration" => {
            if let Some(body) = node.child_by_field_name("body") {
                collect_node(body, source, spans);
            }
        }
        "declaration_list" | "extension_body" => {
            collect_nodes(&named_children(node), source, spans);
        }
        "preproc_if" | "preproc_elif" | "preproc_else" => {
            let condition = node.child_by_field_name("condition");
            for child in named_children(node) {
                if Some(child) != condition {
                    collect_node(child, source, spans);
                }
            }
        }
        "method_declaration"
        | "constructor_declaration"
        | "destructor_declaration"
        | "operator_declaration"
        | "conversion_operator_declaration" => {
            if node.child_by_field_name("body").is_some() {
                push_csharp_span(spans, node);
            }
        }
        "property_declaration" | "indexer_declaration" | "event_declaration" => {
            if node.child_by_field_name("value").is_some() {
                push_csharp_span(spans, node);
            } else if let Some(accessors) = node.child_by_field_name("accessors") {
                for accessor in named_children(accessors) {
                    if accessor.kind() == "accessor_declaration"
                        && accessor.child_by_field_name("body").is_some()
                    {
                        push_csharp_span(spans, accessor);
                    }
                }
            }
        }
        "field_declaration" | "event_field_declaration" => {
            if !is_const_field(node, source) && has_initialized_declarator(node) {
                push_csharp_span(spans, node);
            }
        }
        _ => push_csharp_span(spans, node),
    }
}

fn is_const_field(node: Node<'_>, source: &str) -> bool {
    named_children(node).into_iter().any(|child| {
        child.kind() == "modifier" && &source[child.start_byte()..child.end_byte()] == "const"
    })
}

fn has_initialized_declarator(node: Node<'_>) -> bool {
    named_children(node).into_iter().any(|child| {
        child.kind() == "variable_declaration"
            && named_children(child)
                .into_iter()
                .filter(|decl| decl.kind() == "variable_declarator")
                .any(|decl| {
                    let mut cursor = decl.walk();
                    let has_assign = decl.children(&mut cursor).any(|tok| tok.kind() == "=");
                    has_assign
                })
    })
}

fn push_csharp_span(spans: &mut Vec<(u32, u32)>, node: Node<'_>) {
    push_node_span_skipping(spans, node, "attribute_list", is_comment);
}
