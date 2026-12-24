use super::tree::{first_executable_line_from_spans, named_children, push_node_span_skipping};
use std::collections::BTreeSet;
use tree_sitter::Node;

mod conditional;
mod fields;
use conditional::{body_inside_conditional, collect_conditional_bodies, has_preproc};
use fields::{has_initialized_declarator, is_const_field};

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
    let conditional = no_mistakes_csharp::analyze(source);
    let tree = no_mistakes_csharp::parse_conditional(&conditional)?;
    if tree.root_node().has_error() {
        return None;
    }
    let mut spans = Vec::new();
    collect_nodes(
        &named_children(tree.root_node()),
        source,
        &conditional,
        &mut spans,
    );
    Some((tree, spans))
}

fn is_non_code(node: Node<'_>, _source: &str) -> bool {
    matches!(
        node.kind(),
        "comment"
            | "documentation_comment"
            | "attribute_list"
            | "preproc_if_in_attribute_list"
            | "preproc_endif"
    )
}

fn collect_nodes(
    nodes: &[Node<'_>],
    source: &str,
    conditional: &no_mistakes_csharp::ConditionalSource<'_>,
    spans: &mut Vec<(u32, u32)>,
) {
    for &node in nodes {
        collect_node(node, source, conditional, spans);
    }
}

fn collect_node(
    node: Node<'_>,
    source: &str,
    conditional: &no_mistakes_csharp::ConditionalSource<'_>,
    spans: &mut Vec<(u32, u32)>,
) {
    match node.kind() {
        "comment"
        | "documentation_comment"
        | "using_directive"
        | "extern_alias_directive"
        | "global_attribute"
        | "attribute_list"
        | "shebang_directive"
        | "enum_declaration"
        | "delegate_declaration"
        | "empty_statement"
        | "preproc_define"
        | "preproc_endif"
        | "preproc_undef"
        | "preproc_nullable"
        | "preproc_pragma"
        | "preproc_region"
        | "preproc_endregion"
        | "preproc_line"
        | "preproc_error"
        | "preproc_warning"
        | "ignored_directive" => {}
        "extension_declaration" => {
            for child in named_children(node) {
                if child.kind() == "extension_body" {
                    collect_node(child, source, conditional, spans);
                }
            }
        }
        "file_scoped_namespace_declaration" => {
            let name = node.child_by_field_name("name");
            for child in named_children(node) {
                if Some(child) != name {
                    collect_node(child, source, conditional, spans);
                }
            }
        }
        "namespace_declaration"
        | "class_declaration"
        | "struct_declaration"
        | "interface_declaration"
        | "record_declaration" => {
            collect_base_calls(node, spans);
            if let Some(body) = node.child_by_field_name("body") {
                collect_node(body, source, conditional, spans);
            }
        }
        "declaration_list" | "extension_body" => {
            collect_nodes(&named_children(node), source, conditional, spans);
        }
        "preproc_if" | "preproc_elif" | "preproc_else" => {
            let condition = node.child_by_field_name("condition");
            for child in named_children(node) {
                if Some(child) != condition {
                    collect_node(child, source, conditional, spans);
                }
            }
        }
        "method_declaration"
        | "constructor_declaration"
        | "destructor_declaration"
        | "operator_declaration"
        | "conversion_operator_declaration" => {
            if has_preproc(node) || body_inside_conditional(node, conditional) {
                collect_conditional_bodies(node, source, conditional, spans);
            } else if node.child_by_field_name("body").is_some() {
                push_csharp_span(spans, node);
            }
        }
        "property_declaration" | "indexer_declaration" | "event_declaration" => {
            if node.child_by_field_name("value").is_some() {
                push_csharp_span(spans, node);
            } else if let Some(accessors) = node.child_by_field_name("accessors") {
                for accessor in named_children(accessors) {
                    if accessor.kind() == "accessor_declaration" {
                        if has_preproc(accessor) || body_inside_conditional(accessor, conditional) {
                            collect_conditional_bodies(accessor, source, conditional, spans);
                        } else if accessor.child_by_field_name("body").is_some() {
                            push_csharp_span(spans, accessor);
                        }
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

fn collect_base_calls(node: Node<'_>, spans: &mut Vec<(u32, u32)>) {
    for base_list in named_children(node)
        .into_iter()
        .filter(|child| child.kind() == "base_list")
    {
        for child in named_children(base_list) {
            if matches!(
                child.kind(),
                "primary_constructor_base_type" | "argument_list"
            ) {
                push_csharp_span(spans, child);
            }
        }
    }
}

fn push_csharp_span(spans: &mut Vec<(u32, u32)>, node: Node<'_>) {
    push_node_span_skipping(spans, node, "", is_non_code);
}
