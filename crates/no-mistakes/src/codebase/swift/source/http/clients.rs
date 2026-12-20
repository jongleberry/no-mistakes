use super::clients_calls::visit_call;
use super::clients_expr::{
    merge_request_maps, prop_name, unwrap_swift_expr, url_request_path, url_string_arg, RequestMap,
};
use super::{navigation_parts, string_literal};
use crate::codebase::lang_frontends::{normalize_http_method, NativeHttpCallFact};
use std::collections::{BTreeSet, HashMap, HashSet};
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
    requests: &mut RequestMap,
    sessions: &mut HashSet<String>,
    calls: &mut Vec<NativeHttpCallFact>,
    endpoints: &mut Vec<String>,
) {
    match node.kind() {
        "if_statement" => {
            visit_branches(
                node,
                |k| matches!(k, "statements" | "if_statement"),
                true,
                source,
                urls,
                requests,
                sessions,
                calls,
                endpoints,
            );
            return;
        }
        "switch_statement" => {
            visit_branches(
                node,
                |k| k == "switch_entry",
                false,
                source,
                urls,
                requests,
                sessions,
                calls,
                endpoints,
            );
            return;
        }
        "property_declaration" => {
            if let (Some(name), Some(raw_init)) = (
                prop_name(node, source),
                node.named_children(&mut node.walk()).last(),
            ) {
                let init = unwrap_swift_expr(raw_init);
                if let Some(path) = url_string_arg(init, source) {
                    urls.insert(name, path);
                } else if let Some(path) = url_request_path(init, source, urls) {
                    requests.insert(name, BTreeSet::from([(path, "GET".into())]));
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
                        requests.insert(name.to_owned(), BTreeSet::from([(path, "GET".into())]));
                    }
                } else if let Some((recv, member)) = navigation_parts(lhs, source) {
                    if member == "httpMethod" {
                        if let Some(entries) = requests.get_mut(&source[recv.byte_range()]) {
                            let next = string_literal(rhs, source)
                                .map_or_else(|| "*".into(), |raw| normalize_http_method(&raw));
                            *entries = entries
                                .iter()
                                .map(|(path, _)| (path.clone(), next.clone()))
                                .collect();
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
                let line = node.start_position().row + 1;
                if let Some(entries) = requests.get(&source[arg.byte_range()]) {
                    for (path, method) in entries {
                        calls.push(NativeHttpCallFact {
                            method: method.clone(),
                            path: path.clone(),
                            line,
                        });
                    }
                } else if let Some(path) = url_request_path(arg, source, urls) {
                    calls.push(NativeHttpCallFact {
                        method: "GET".into(),
                        path,
                        line,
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

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Swift client walker state across branches"
)]
fn visit_branches(
    node: Node<'_>,
    is_branch: impl Fn(&str) -> bool,
    keep_fallthrough: bool,
    source: &str,
    urls: &mut HashMap<String, String>,
    requests: &mut RequestMap,
    sessions: &mut HashSet<String>,
    calls: &mut Vec<NativeHttpCallFact>,
    endpoints: &mut Vec<String>,
) {
    let mut branches = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if is_branch(child.kind()) {
            let mut branch_req = requests.clone();
            visit(
                child,
                source,
                urls,
                &mut branch_req,
                sessions,
                calls,
                endpoints,
            );
            branches.push(branch_req);
        } else {
            visit(child, source, urls, requests, sessions, calls, endpoints);
        }
    }
    if keep_fallthrough && branches.len() == 1 {
        branches.push(requests.clone());
    }
    if !branches.is_empty() {
        *requests = merge_request_maps(branches);
    }
}
