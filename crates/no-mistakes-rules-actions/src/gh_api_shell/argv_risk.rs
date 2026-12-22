//! Risk classification and `graphql` detection for `gh api` endpoint path nodes.

use super::words::decode_static;
use tree_sitter::Node;

pub(super) enum Risk {
    Clean,
    Unsafe(char),
    Unanalyzable(&'static str),
}

pub(super) fn node_risk(script: &str, node: Node<'_>) -> Risk {
    match node.kind() {
        "raw_string" | "ansi_c_string" | "string" => Risk::Clean,
        "word" | "number" | "extglob_pattern" => scan_unquoted(&script[node.byte_range()]),
        "concatenation" => {
            let mut result = Risk::Clean;
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                match node_risk(script, child) {
                    Risk::Unsafe(ch) => return Risk::Unsafe(ch),
                    Risk::Unanalyzable(msg) => result = Risk::Unanalyzable(msg),
                    Risk::Clean => {}
                }
            }
            result
        }
        "simple_expansion"
        | "expansion"
        | "command_substitution"
        | "process_substitution"
        | "arithmetic_expansion" => Risk::Unanalyzable("unquoted shell expansion in `gh api` path"),
        _ => Risk::Unanalyzable("unrecognized syntax in `gh api` path"),
    }
}

pub(super) fn starts_with_static_non_flag(script: &str, node: Node<'_>) -> bool {
    let mut static_prefix = String::new();
    collect_static_prefix(script, node, &mut static_prefix);
    static_prefix.chars().next().is_some_and(|ch| ch != '-')
}

pub(super) fn is_graphql_endpoint(script: &str, node: Node<'_>) -> Option<bool> {
    if !script[node.byte_range()].contains("${{") {
        if let Some(decoded) = decode_static(script, node) {
            return Some(decoded == "graphql");
        }
    }
    let mut static_prefix = String::new();
    collect_static_prefix(script, node, &mut static_prefix);
    if !static_prefix.is_empty() && !"graphql".starts_with(&static_prefix) {
        return Some(false);
    }
    if node_contains_slash(script, node) {
        return Some(false);
    }
    None
}

fn collect_static_prefix(script: &str, node: Node<'_>, out: &mut String) {
    match node.kind() {
        "string" | "concatenation" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                let before = out.len();
                collect_static_prefix(script, child, out);
                if (out.len() == before && !is_empty_static(child))
                    || script[child.byte_range()].contains("${{")
                {
                    break;
                }
            }
        }
        "string_content" => {
            let raw = &script[node.byte_range()];
            out.push_str(raw.split("${{").next().unwrap_or(raw));
        }
        _ => {
            if let Some(s) = decode_static(script, node) {
                out.push_str(&s);
            }
        }
    }
}

fn is_empty_static(node: Node<'_>) -> bool {
    matches!(node.kind(), "raw_string" | "string") && node.byte_range().len() == 2
}

fn node_contains_slash(script: &str, node: Node<'_>) -> bool {
    let mut cursor = node.walk();
    match node.kind() {
        "string_content" | "word" | "raw_string" => script[node.byte_range()].contains('/'),
        "string" | "concatenation" => node
            .named_children(&mut cursor)
            .any(|child| node_contains_slash(script, child)),
        _ => false,
    }
}

fn scan_unquoted(raw: &str) -> Risk {
    let mut has_gha = false;
    let mut i = 0;
    while i < raw.len() {
        if raw[i..].starts_with("${{") {
            let Some(end) = raw[i + 3..].find("}}") else {
                return Risk::Unanalyzable("unclosed `${{` expression in `gh api` path");
            };
            has_gha = true;
            i += 3 + end + 2;
            continue;
        }
        let ch = raw[i..].chars().next().expect("char boundary");
        if ch == '\\' {
            i += 1;
            if let Some(next) = raw[i..].chars().next() {
                i += next.len_utf8();
            }
            continue;
        }
        if matches!(ch, '?' | '*' | '[' | '&') {
            return Risk::Unsafe(ch);
        }
        i += ch.len_utf8();
    }
    if has_gha {
        Risk::Unanalyzable("unquoted GitHub expression in `gh api` path")
    } else {
        Risk::Clean
    }
}
