use super::clients_expr::url_string_arg;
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
        let in_request = urls.values().any(|p| p == &path);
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

pub(super) fn session_parameters(
    node: Node<'_>,
    source: &str,
) -> std::collections::HashSet<String> {
    node.named_children(&mut node.walk())
        .filter(|n| n.kind() == "parameter")
        .filter_map(|param| {
            let mut name = None;
            for child in param.named_children(&mut param.walk()) {
                let text = &source[child.byte_range()];
                match child.kind() {
                    "simple_identifier" => name = Some(text.to_owned()),
                    "user_type" if matches!(text, "URLSession" | "Foundation.URLSession") => {
                        return name
                    }
                    _ => {}
                }
            }
            None
        })
        .collect()
}

pub(super) fn sent_request<'a>(
    node: Node<'a>,
    callee: Node<'a>,
    source: &str,
    sessions: &std::collections::HashSet<String>,
) -> Option<Node<'a>> {
    let (recv, member) = navigation_parts(callee, source)?;
    let receiver = &source[recv.byte_range()];
    if !matches!(
        receiver,
        "URLSession.shared" | "Foundation.URLSession.shared"
    ) && !sessions.contains(receiver)
    {
        return None;
    }
    let label = match member.as_str() {
        "dataTask" | "downloadTask" | "uploadTask" => "with",
        "data" | "download" | "upload" | "bytes" => "for",
        _ => return None,
    };
    let args = labeled_args(node, source);
    let (name, value) = args.first()?;
    (name.as_deref() == Some(label)).then_some(*value)
}
