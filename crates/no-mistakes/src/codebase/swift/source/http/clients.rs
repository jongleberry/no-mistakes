use super::clients_calls::visit_call;
use super::{labeled_args, navigation_parts, string_literal};
use crate::codebase::lang_frontends::{
    normalize_http_method, static_client_path, NativeHttpCallFact,
};
use std::collections::HashMap;
use tree_sitter::{Node, Tree};

pub(super) fn extract(tree: &Tree, source: &str) -> (Vec<NativeHttpCallFact>, Vec<String>) {
    let mut calls = Vec::new();
    let mut endpoints = Vec::new();
    scope(tree.root_node(), source, &mut calls, &mut endpoints);
    calls.sort();
    calls.dedup();
    endpoints.sort();
    endpoints.dedup();
    (calls, endpoints)
}

fn scope(
    node: Node<'_>,
    source: &str,
    calls: &mut Vec<NativeHttpCallFact>,
    endpoints: &mut Vec<String>,
) {
    let mut urls: HashMap<String, String> = HashMap::new();
    let mut request_urls: HashMap<String, (String, usize)> = HashMap::new();
    let mut pending_methods: HashMap<String, String> = HashMap::new();
    visit(
        node,
        source,
        &mut urls,
        &mut request_urls,
        &mut pending_methods,
        calls,
        endpoints,
    );
    // Flush URLRequest variables that had no explicit httpMethod assignment.
    for (var, (path, line)) in request_urls {
        let method = pending_methods
            .remove(&var)
            .unwrap_or_else(|| "GET".to_string());
        calls.push(NativeHttpCallFact { method, path, line });
    }
}

fn visit(
    node: Node<'_>,
    source: &str,
    urls: &mut HashMap<String, String>,
    request_urls: &mut HashMap<String, (String, usize)>,
    pending_methods: &mut HashMap<String, String>,
    calls: &mut Vec<NativeHttpCallFact>,
    endpoints: &mut Vec<String>,
) {
    match node.kind() {
        "property_declaration" => {
            if let (Some(name), Some(raw_init)) = (
                prop_name(node, source),
                node.named_children(&mut node.walk()).last(),
            ) {
                let init = unwrap_swift_expr(raw_init);
                if let Some(path) = url_string_arg(init, source) {
                    urls.insert(name, path);
                } else if let Some(path) = url_request_path(init, source, urls) {
                    request_urls.insert(name, (path, node.start_position().row + 1));
                }
            }
        }
        "assignment" => {
            if let (Some(raw_lhs), Some(rhs)) = (node.named_child(0), node.named_child(1)) {
                let lhs = unwrap_swift_expr(raw_lhs);
                if lhs.kind() == "navigation_expression" {
                    if let Some((recv, member)) = navigation_parts(lhs, source) {
                        if member == "httpMethod" {
                            if let Some(method) = string_literal(rhs, source) {
                                let var = source.get(recv.byte_range()).unwrap_or("").trim();
                                pending_methods
                                    .insert(var.to_string(), normalize_http_method(&method));
                            }
                        }
                    }
                }
            }
        }
        "call_expression" | "constructor_expression" => {
            visit_call(node, source, urls, request_urls, calls, endpoints);
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if matches!(child.kind(), "function_declaration" | "lambda_literal") {
            scope(child, source, calls, endpoints);
            continue;
        }
        visit(
            child,
            source,
            urls,
            request_urls,
            pending_methods,
            calls,
            endpoints,
        );
    }
}

fn unwrap_swift_expr(mut node: Node<'_>) -> Node<'_> {
    while matches!(
        node.kind(),
        "postfix_expression" | "directly_assignable_expression" | "parenthesized_expression"
    ) {
        let Some(inner) = node
            .child_by_field_name("target")
            .or_else(|| node.named_child(0))
        else {
            break;
        };
        node = inner;
    }
    node
}

pub(super) fn url_string_arg(node: Node<'_>, source: &str) -> Option<String> {
    if node.kind() != "call_expression" {
        return None;
    }
    let callee = node.named_child(0)?;
    if source.get(callee.byte_range())?.trim() != "URL" {
        return None;
    }
    let args = labeled_args(node, source);
    let (_, val) = args.iter().find(|(l, _)| l.as_deref() == Some("string"))?;
    let raw = string_literal(*val, source)?;
    static_client_path(&raw, false)
}

fn url_request_path(
    node: Node<'_>,
    source: &str,
    urls: &HashMap<String, String>,
) -> Option<String> {
    if node.kind() != "call_expression" {
        return None;
    }
    let callee = node.named_child(0)?;
    if source.get(callee.byte_range())?.trim() != "URLRequest" {
        return None;
    }
    let args = labeled_args(node, source);
    let (_, raw_val) = args.iter().find(|(l, _)| l.as_deref() == Some("url"))?;
    let val = unwrap_swift_expr(*raw_val);
    if val.kind() == "simple_identifier" {
        return urls.get(source.get(val.byte_range())?.trim()).cloned();
    }
    url_string_arg(val, source)
}

fn prop_name(node: Node<'_>, source: &str) -> Option<String> {
    let pat = node
        .named_children(&mut node.walk())
        .find(|n| n.kind() == "pattern")?;
    Some(source.get(pat.byte_range())?.trim().to_string())
}
