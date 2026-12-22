//! Shell word decoding, static-prefix splitting, and plain command-prefix stripping.

use crate::cache_key_policy::shell_bash::{push_ansi_c, push_double_quoted, push_unquoted};
use tree_sitter::Node;

pub(super) struct WordParts {
    pub(super) prefix: String,
    pub(super) is_dynamic: bool,
}

pub(super) fn node_text<'a>(script: &'a str, node: Node<'_>) -> &'a str {
    script.get(node.byte_range()).unwrap_or("")
}

pub(super) fn decode_static(script: &str, node: Node<'_>) -> Option<String> {
    let mut out = String::new();
    match node.kind() {
        "word" | "number" => push_unquoted(node_text(script, node), &mut out),
        "raw_string" => {
            out.push_str(
                node_text(script, node)
                    .strip_prefix('\'')?
                    .strip_suffix('\'')?,
            );
        }
        "ansi_c_string" => push_ansi_c(node_text(script, node), &mut out),
        "string" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if child.kind() != "string_content" {
                    return None;
                }
                push_double_quoted(node_text(script, child), &mut out);
            }
        }
        "command_name" | "concatenation" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                out.push_str(&decode_static(script, child)?);
            }
        }
        _ => return None,
    }
    (!out.contains("${{")).then_some(out)
}

pub(super) fn split_word_prefix(script: &str, node: Node<'_>) -> WordParts {
    if let Some(prefix) = decode_static(script, node) {
        return WordParts {
            prefix,
            is_dynamic: false,
        };
    }
    let mut prefix = String::new();
    collect_static_prefix(script, node, &mut prefix);
    WordParts {
        prefix,
        is_dynamic: true,
    }
}

fn collect_static_prefix(script: &str, node: Node<'_>, out: &mut String) {
    match node.kind() {
        "string" | "concatenation" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                let before = out.len();
                collect_static_prefix(script, child, out);
                if (out.len() == before && !is_empty_static(child))
                    || node_text(script, child).contains("${{")
                {
                    break;
                }
            }
        }
        "string_content" => {
            let raw = node_text(script, node);
            let head = raw.split("${{").next().unwrap_or(raw);
            push_double_quoted(head, out);
        }
        "word" => {
            let raw = node_text(script, node);
            let head = raw.split("${{").next().unwrap_or(raw);
            push_unquoted(head, out);
        }
        "raw_string" => {
            let inner = node_text(script, node);
            let stripped = inner
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
                .unwrap_or(inner);
            let head = stripped.split("${{").next().unwrap_or(stripped);
            out.push_str(head);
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

pub(super) fn can_expand_to_multiple_args(script: &str, node: Node<'_>) -> bool {
    match node.kind() {
        "simple_expansion" | "expansion" | "command_substitution" => true,
        "word" => node_text(script, node).contains("${{"),
        "string" => {
            let mut cursor = node.walk();
            let found = node.named_children(&mut cursor).any(|child| {
                let raw = node_text(script, child);
                (child.kind() == "simple_expansion" && raw == "$@")
                    || (child.kind() == "expansion" && is_quoted_array_expansion(raw))
            });
            found
        }
        "concatenation" => {
            let mut cursor = node.walk();
            let found = node
                .named_children(&mut cursor)
                .any(|child| can_expand_to_multiple_args(script, child));
            found
        }
        _ => false,
    }
}

fn is_quoted_array_expansion(raw: &str) -> bool {
    let Some(inner) = raw.strip_prefix("${").and_then(|s| s.strip_suffix('}')) else {
        return false;
    };
    if inner.starts_with('#') {
        return false;
    }
    inner == "@"
        || inner
            .strip_prefix('@')
            .is_some_and(|rest| rest.starts_with([':', '-', '+', '=', '?', '/', '#', '%']))
        || inner.contains("[@]")
}

pub(super) fn skip_command_prefixes<'a>(script: &str, mut words: &'a [Node<'a>]) -> &'a [Node<'a>] {
    loop {
        let Some(&head) = words.first() else {
            return words;
        };
        let Some(name) = decode_static(script, head) else {
            return words;
        };
        let is_env = match name.as_str() {
            "env" => true,
            "command" | "exec" | "time" => false,
            _ => return words,
        };
        words = words.get(1..).unwrap_or(&[]);
        let mut after_dash = false;
        while let Some(&node) = words.first() {
            let Some(word) = decode_static(script, node) else {
                return words;
            };
            if !after_dash && word == "--" {
                after_dash = true;
                words = words.get(1..).unwrap_or(&[]);
            } else if !after_dash
                && is_env
                && matches!(word.as_str(), "-u" | "--unset" | "-S" | "--split-string")
            {
                let step = words.len().min(2);
                words = words.get(step..).unwrap_or(&[]);
            } else if (!after_dash && word.starts_with('-'))
                || (is_env && word.contains('=') && !word.starts_with('='))
            {
                words = words.get(1..).unwrap_or(&[]);
            } else {
                break;
            }
        }
    }
}
