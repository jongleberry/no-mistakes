use super::string_literal;
use crate::codebase::lang_frontends::{join_route_prefix, normalize_route_path};
use tree_sitter::Node;

pub(super) fn join_literal_segments(
    args: &[(Option<String>, Node<'_>)],
    source: &str,
) -> Option<String> {
    let mut joined = String::new();
    let mut found = false;
    for (label, val) in args {
        if matches!(label.as_deref(), Some("use" | "method" | "body")) {
            continue;
        }
        let seg = string_literal(*val, source)?;
        if seg.contains("\\(") {
            return None;
        }
        joined = join_route_prefix(&joined, &seg);
        found = true;
    }
    found.then_some(joined)
}

pub(super) fn handler_from_args(
    args: &[(Option<String>, Node<'_>)],
    source: &str,
) -> Option<String> {
    let (_, val) = args
        .iter()
        .find(|(label, _)| label.as_deref() == Some("use"))?;
    let text = source.get(val.byte_range())?.trim();
    if text.is_empty() || text.starts_with('{') {
        return None;
    }
    Some(text.to_string())
}

pub(super) fn lambda_first_param(lambda: Node<'_>, source: &str) -> Option<String> {
    let mut cursor = lambda.walk();
    let sig = lambda.named_children(&mut cursor).find(|n| {
        matches!(
            n.kind(),
            "lambda_function_type" | "lambda_function_signature"
        )
    })?;
    let mut stack = vec![sig];
    while let Some(cur) = stack.pop() {
        if cur.kind() == "simple_identifier" {
            let text = source.get(cur.byte_range())?.trim();
            if !text.is_empty() {
                return Some(text.to_string());
            }
        }
        let mut c = cur.walk();
        let children: Vec<_> = cur.named_children(&mut c).collect();
        for child in children.into_iter().rev() {
            stack.push(child);
        }
    }
    None
}

pub(super) fn join_if(base: &str, path: &str) -> String {
    if base.is_empty() {
        normalize_route_path(path)
    } else {
        join_route_prefix(base, path)
    }
}

pub(super) fn swift_http_verb(name: &str) -> Option<&'static str> {
    match name {
        "get" => Some("GET"),
        "post" => Some("POST"),
        "put" => Some("PUT"),
        "patch" => Some("PATCH"),
        "delete" => Some("DELETE"),
        "head" => Some("HEAD"),
        "options" => Some("OPTIONS"),
        _ => None,
    }
}
