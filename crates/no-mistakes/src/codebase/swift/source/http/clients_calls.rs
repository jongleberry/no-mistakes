use super::clients::url_string_arg;
use super::{
    labeled_args, method_from_expr, navigation_parts, raw_endpoint_string, string_literal,
};
use crate::codebase::lang_frontends::{static_client_path, NativeHttpCallFact};
use std::collections::HashMap;
use tree_sitter::Node;

pub(super) fn visit_call(
    node: Node<'_>,
    source: &str,
    urls: &HashMap<String, String>,
    request_urls: &HashMap<String, (String, usize)>,
    calls: &mut Vec<NativeHttpCallFact>,
    endpoints: &mut Vec<String>,
) {
    let args = labeled_args(node, source);
    let line = node.start_position().row + 1;
    if let Some((_, path_node)) = args.iter().find(|(l, _)| l.as_deref() == Some("path")) {
        if let Some(pattern) = raw_endpoint_string(*path_node, source) {
            endpoints.push(pattern.clone());
            let method = args
                .iter()
                .find(|(l, _)| l.as_deref() == Some("method"))
                .and_then(|(_, v)| method_from_expr(*v, source))
                .unwrap_or_else(|| "*".to_string());
            if !pattern.contains('*') {
                if let Some(client_path) = static_client_path(&pattern, false) {
                    calls.push(NativeHttpCallFact {
                        method,
                        path: client_path,
                        line,
                    });
                }
            }
        }
    }
    if let Some(path) = url_string_arg(node, source) {
        let in_request =
            request_urls.values().any(|(p, _)| p == &path) || urls.values().any(|p| p == &path);
        if !in_request {
            calls.push(NativeHttpCallFact {
                method: "*".to_string(),
                path,
                line,
            });
        }
    }
    if !args.iter().any(|(l, _)| l.as_deref() == Some("use")) {
        record_client_verb_call(node, source, &args, line, calls);
    }
}

fn record_client_verb_call(
    node: Node<'_>,
    source: &str,
    args: &[(Option<String>, Node<'_>)],
    line: usize,
    calls: &mut Vec<NativeHttpCallFact>,
) {
    let Some(callee) = node
        .named_child(0)
        .filter(|n| n.kind() == "navigation_expression")
    else {
        return;
    };
    let Some((_, member)) = navigation_parts(callee, source) else {
        return;
    };
    let Some(verb) = client_verb(&member) else {
        return;
    };
    let Some(raw) = args
        .first()
        .and_then(|(_, arg)| string_literal(*arg, source))
    else {
        return;
    };
    if let Some(path) = static_client_path(&raw, false) {
        calls.push(NativeHttpCallFact {
            method: verb.to_string(),
            path,
            line,
        });
    }
}

fn client_verb(name: &str) -> Option<&'static str> {
    match name {
        "get" => Some("GET"),
        "post" => Some("POST"),
        "put" => Some("PUT"),
        "patch" => Some("PATCH"),
        "delete" => Some("DELETE"),
        _ => None,
    }
}
