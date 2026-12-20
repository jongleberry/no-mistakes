use super::super::http_evidence::{
    normalize_http_method, static_client_path, unquote_any_string, NativeHttpCallFact,
};
use std::collections::HashSet;
use tree_sitter::{Node, Tree};

pub(crate) fn extract_go_facts_from_tree(tree: &Tree, source: &str) -> Vec<NativeHttpCallFact> {
    let root = tree.root_node();
    let http_aliases = collect_http_aliases(root, source);
    let mut calls = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "call_expression" {
            if let Some(fact) = extract_call(node, source, &http_aliases) {
                calls.push(fact);
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    calls.sort();
    calls.dedup();
    calls
}

fn collect_http_aliases(root: Node<'_>, source: &str) -> HashSet<String> {
    let mut aliases = HashSet::new();
    let mut stack = vec![root];
    let mut saw_import = false;
    while let Some(node) = stack.pop() {
        if node.kind() == "import_spec" {
            saw_import = true;
            let path = node
                .child_by_field_name("path")
                .and_then(|p| source.get(p.byte_range()))
                .and_then(unquote_any_string);
            if path == Some("net/http") {
                let alias = node
                    .child_by_field_name("name")
                    .and_then(|n| source.get(n.byte_range()))
                    .unwrap_or("http");
                if alias != "_" {
                    aliases.insert(alias.to_string());
                }
            }
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    if !saw_import {
        // Bare snippets without imports still accept standard `http.*` calls.
        aliases.insert("http".to_string());
    }
    aliases
}

fn extract_call(
    node: Node<'_>,
    source: &str,
    aliases: &HashSet<String>,
) -> Option<NativeHttpCallFact> {
    let func = node.child_by_field_name("function")?;
    if func.kind() != "selector_expression" {
        return None;
    }
    let operand = source
        .get(func.child_by_field_name("operand")?.byte_range())?
        .trim();
    if !aliases.contains(operand) {
        return None;
    }
    let field = source
        .get(func.child_by_field_name("field")?.byte_range())?
        .trim();
    let args = call_args(node);
    let line = node.start_position().row + 1;
    let (method, url_arg) = match field {
        "Get" => ("GET".to_string(), args.first().copied()?),
        "Post" | "PostForm" => ("POST".to_string(), args.first().copied()?),
        "Head" => ("HEAD".to_string(), args.first().copied()?),
        "NewRequest" => (
            go_method_arg(args.first().copied()?, source, aliases)?,
            args.get(1).copied()?,
        ),
        "NewRequestWithContext" => (
            go_method_arg(args.get(1).copied()?, source, aliases)?,
            args.get(2).copied()?,
        ),
        _ => return None,
    };
    let raw_url = string_literal(url_arg, source)?;
    Some(NativeHttpCallFact {
        method,
        path: static_client_path(&raw_url, false)?,
        line,
    })
}

fn go_method_arg(node: Node<'_>, source: &str, aliases: &HashSet<String>) -> Option<String> {
    if let Some(lit) = string_literal(node, source) {
        return Some(normalize_http_method(&lit));
    }
    if node.kind() == "selector_expression" {
        let op = source
            .get(node.child_by_field_name("operand")?.byte_range())?
            .trim();
        let field = source
            .get(node.child_by_field_name("field")?.byte_range())?
            .trim();
        if aliases.contains(op) {
            if let Some(verb) = field.strip_prefix("Method") {
                return Some(normalize_http_method(verb));
            }
        }
    }
    None
}

fn string_literal(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "interpreted_string_literal" | "raw_string_literal" => source
            .get(node.byte_range())
            .and_then(unquote_any_string)
            .map(str::to_string),
        "parenthesized_expression" => string_literal(node.named_child(0)?, source),
        _ => None,
    }
}

fn call_args(node: Node<'_>) -> Vec<Node<'_>> {
    let Some(args) = node.child_by_field_name("arguments") else {
        return Vec::new();
    };
    let mut cursor = args.walk();
    args.named_children(&mut cursor).collect()
}
