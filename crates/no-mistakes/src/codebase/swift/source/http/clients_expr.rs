use super::{labeled_args, string_literal};
use crate::codebase::lang_frontends::static_client_path;
use std::collections::{BTreeSet, HashMap};
use tree_sitter::Node;

pub(super) type RequestMap = HashMap<String, BTreeSet<(String, String)>>;

pub(super) fn merge_request_maps(branches: Vec<RequestMap>) -> RequestMap {
    let mut merged: RequestMap = HashMap::new();
    for branch in branches {
        for (name, entries) in branch {
            merged.entry(name).or_default().extend(entries);
        }
    }
    merged
}

pub(super) fn unwrap_swift_expr(mut node: Node<'_>) -> Node<'_> {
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

pub(super) fn url_request_path(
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

pub(super) fn prop_name(node: Node<'_>, source: &str) -> Option<String> {
    let pat = node
        .named_children(&mut node.walk())
        .find(|n| n.kind() == "pattern")?;
    Some(source.get(pat.byte_range())?.trim().to_string())
}
