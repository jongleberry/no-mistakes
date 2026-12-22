//! Risk classification and `graphql` detection for `gh api` endpoint path nodes.

use super::words::{decode_static, node_text, split_word_prefix};
use tree_sitter::Node;

pub(super) enum Risk {
    Clean,
    Unsafe(char),
    Unanalyzable(&'static str),
}

pub(super) fn node_risk(script: &str, node: Node<'_>) -> Risk {
    match node.kind() {
        "raw_string" | "ansi_c_string" | "string" => Risk::Clean,
        "word" | "number" | "extglob_pattern" => scan_unquoted(node_text(script, node)),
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

pub(super) fn is_graphql_endpoint(script: &str, node: Node<'_>) -> Option<bool> {
    if !node_text(script, node).contains("${{") {
        if let Some(decoded) = decode_static(script, node) {
            return Some(decoded == "graphql");
        }
    }
    let parts = split_word_prefix(script, node);
    if !parts.prefix.is_empty() && !"graphql".starts_with(&parts.prefix) {
        return Some(false);
    }
    if node_contains_slash(script, node) {
        return Some(false);
    }
    None
}

fn node_contains_slash(script: &str, node: Node<'_>) -> bool {
    let mut cursor = node.walk();
    match node.kind() {
        "string_content" | "word" | "raw_string" => node_text(script, node).contains('/'),
        "string" | "concatenation" => node
            .named_children(&mut cursor)
            .any(|child| node_contains_slash(script, child)),
        _ => false,
    }
}

fn scan_unquoted(raw: &str) -> Risk {
    let mut has_gha = false;
    let mut rest = raw;
    while !rest.is_empty() {
        if let Some(after_open) = rest.strip_prefix("${{") {
            let Some((_, after_close)) = after_open.split_once("}}") else {
                return Risk::Unanalyzable("unclosed `${{` expression in `gh api` path");
            };
            has_gha = true;
            rest = after_close;
            continue;
        }
        let mut chars = rest.chars();
        let Some(ch) = chars.next() else {
            break;
        };
        if ch == '\\' {
            chars.next();
            rest = chars.as_str();
            continue;
        }
        if matches!(ch, '?' | '*' | '[' | '&') {
            return Risk::Unsafe(ch);
        }
        rest = chars.as_str();
    }
    if has_gha {
        Risk::Unanalyzable("unquoted GitHub expression in `gh api` path")
    } else {
        Risk::Clean
    }
}
