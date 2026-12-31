use super::super::SwiftFileFacts;
use crate::codebase::lang_frontends::normalize_http_method;
use regex::Regex;
use std::sync::OnceLock;
use tree_sitter::Node;

mod clients;
mod clients_calls;
mod clients_expr;
mod routes;
mod routes_calls;
mod routes_env;
mod routes_helpers;

pub fn extract_routes_from_tree(
    tree: &tree_sitter::Tree,
    source: &str,
) -> Vec<crate::codebase::lang_frontends::NativeRouteFact> {
    routes::extract(tree, source)
}

pub(super) fn collect(tree: &tree_sitter::Tree, source: &str, file: &mut SwiftFileFacts) {
    file.routes = routes::extract(tree, source);
    let (client_facts, endpoints) = clients::extract(tree, source);
    file.http_call_facts = client_facts;
    file.endpoint_paths = endpoints;
}

pub(super) fn may_have_facts(masked_source: &str) -> bool {
    static SWIFT_HTTP_EVIDENCE: OnceLock<Regex> = OnceLock::new();
    SWIFT_HTTP_EVIDENCE
        .get_or_init(|| {
            Regex::new(
                r"URL\s*\(\s*string\s*:|(?-u:\b)path\s*:|\.\s*(?:post|delete|head|on|get|group|options|put|patch)\s*\??\s*\(",
            )
            .expect("valid Swift HTTP evidence regex")
        })
        .is_match(masked_source)
}

pub fn labeled_args<'a>(node: Node<'a>, source: &str) -> Vec<(Option<String>, Node<'a>)> {
    let Some(suffix) = node
        .named_children(&mut node.walk())
        .find(|n| matches!(n.kind(), "call_suffix" | "constructor_suffix"))
    else {
        return Vec::new();
    };
    let Some(value_args) = suffix
        .named_children(&mut suffix.walk())
        .find(|n| n.kind() == "value_arguments")
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut cursor = value_args.walk();
    for arg in value_args
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "value_argument")
    {
        let label = arg
            .child_by_field_name("name")
            .and_then(|n| source.get(n.byte_range()))
            .map(|s| s.trim().to_string());
        let val = arg
            .child_by_field_name("value")
            .or_else(|| arg.named_children(&mut arg.walk()).last());
        if let Some(val) = val {
            out.push((label, val));
        }
    }
    out
}

pub fn trailing_closure(node: Node<'_>) -> Option<Node<'_>> {
    let mut cursor = node.walk();
    let suffix = node
        .named_children(&mut cursor)
        .find(|n| n.kind() == "call_suffix")?;
    let mut sc = suffix.walk();
    for child in suffix.named_children(&mut sc) {
        if child.kind() == "lambda_literal" {
            return Some(child);
        }
        if matches!(child.kind(), "annotated_lambda" | "value_arguments") {
            let mut inner = child.walk();
            let found = child
                .named_children(&mut inner)
                .find(|n| n.kind() == "lambda_literal");
            if found.is_some() {
                return found;
            }
        }
    }
    None
}

pub(super) fn navigation_parts<'a>(node: Node<'a>, source: &str) -> Option<(Node<'a>, String)> {
    let recv = node
        .child_by_field_name("target")
        .or_else(|| node.named_child(0))?;
    let suffix = node
        .child_by_field_name("suffix")
        .or_else(|| node.named_child(1))?;
    let member = source
        .get(suffix.byte_range())?
        .trim()
        .trim_start_matches('.')
        .to_string();
    Some((recv, member))
}

pub(super) fn string_literal(node: Node<'_>, source: &str) -> Option<String> {
    if !matches!(
        node.kind(),
        "line_string_literal" | "multi_line_string_literal"
    ) {
        return None;
    }
    let mut cursor = node.walk();
    if node
        .named_children(&mut cursor)
        .any(|c| c.kind() == "interpolated_expression")
    {
        return None;
    }
    let raw = source.get(node.byte_range())?;
    if node.kind() == "multi_line_string_literal" {
        raw.strip_prefix("\"\"\"")?
            .strip_suffix("\"\"\"")
            .map(|s| s.trim().to_string())
    } else {
        raw.strip_prefix('"')?.strip_suffix('"').map(str::to_string)
    }
}

pub(super) fn raw_endpoint_string(node: Node<'_>, source: &str) -> Option<String> {
    if node.kind() != "line_string_literal" {
        return None;
    }
    let raw = source.get(node.byte_range())?;
    let inner = raw.strip_prefix('"')?.strip_suffix('"')?;
    Some(super::swift_path_pattern(inner))
}

pub(super) fn method_from_expr(node: Node<'_>, source: &str) -> Option<String> {
    let text = source.get(node.byte_range())?.trim();
    let last = text.rsplit('.').next().unwrap_or(text);
    let upper = last.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS"
    )
    .then(|| normalize_http_method(&upper))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "http_tests.rs"]
mod tests;
