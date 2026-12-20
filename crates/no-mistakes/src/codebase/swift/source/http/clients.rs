use super::clients_calls::visit_call;
use super::{labeled_args, navigation_parts, string_literal};
use crate::codebase::lang_frontends::{
    normalize_http_method, static_client_path, NativeHttpCallFact,
};
use std::collections::{HashMap, HashSet};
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
    let mut requests = HashMap::new();
    let mut sessions = super::clients_calls::session_parameters(node, source);
    visit(
        node,
        source,
        &mut urls,
        &mut requests,
        &mut sessions,
        calls,
        endpoints,
    );
}

fn visit(
    node: Node<'_>,
    source: &str,
    urls: &mut HashMap<String, String>,
    requests: &mut HashMap<String, (String, String)>,
    sessions: &mut HashSet<String>,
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
                    requests.insert(name, (path, "GET".into()));
                } else if matches!(
                    &source[init.byte_range()],
                    "URLSession.shared" | "Foundation.URLSession.shared"
                ) {
                    sessions.insert(name);
                }
            }
        }
        "assignment" => {
            if let (Some(raw_lhs), Some(rhs)) = (node.named_child(0), node.named_child(1)) {
                let lhs = unwrap_swift_expr(raw_lhs);
                if lhs.kind() == "simple_identifier" {
                    let name = &source[lhs.byte_range()];
                    requests.remove(name);
                    if let Some(path) = url_request_path(rhs, source, urls) {
                        requests.insert(name.to_owned(), (path, "GET".into()));
                    }
                } else if let Some((recv, member)) = navigation_parts(lhs, source) {
                    if member == "httpMethod" {
                        if let Some((_, method)) = requests.get_mut(&source[recv.byte_range()]) {
                            *method = string_literal(rhs, source)
                                .map_or_else(|| "*".into(), |raw| normalize_http_method(&raw));
                        }
                    }
                }
            }
        }
        "call_expression" | "constructor_expression" => {
            let Some(callee) = node.named_child(0) else {
                return;
            };
            if &source[callee.byte_range()] == "URLRequest" {
                // Its nested URL is only evidence when a session sends the request.
                return;
            }
            if let Some(arg) = super::clients_calls::sent_request(node, callee, source, sessions) {
                let request = requests
                    .get(&source[arg.byte_range()])
                    .cloned()
                    .or_else(|| {
                        url_request_path(arg, source, urls).map(|path| (path, "GET".into()))
                    });
                if let Some((path, method)) = request {
                    calls.push(NativeHttpCallFact {
                        method,
                        path,
                        line: node.start_position().row + 1,
                    });
                }
            }
            visit_call(node, source, urls, calls, endpoints);
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if matches!(child.kind(), "function_declaration" | "lambda_literal") {
            scope(child, source, calls, endpoints);
            continue;
        }
        visit(child, source, urls, requests, sessions, calls, endpoints);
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
