//! Shell word decoding and plain command-prefix stripping for `gh_api_shell`.

use crate::cache_key_policy::shell_bash::{push_ansi_c, push_double_quoted, push_unquoted};
use tree_sitter::Node;

pub(super) fn decode_static(script: &str, node: Node<'_>) -> Option<String> {
    let mut out = String::new();
    match node.kind() {
        "word" | "number" => push_unquoted(&script[node.byte_range()], &mut out),
        "raw_string" => {
            out.push_str(
                script[node.byte_range()]
                    .strip_prefix('\'')?
                    .strip_suffix('\'')?,
            );
        }
        "ansi_c_string" => push_ansi_c(&script[node.byte_range()], &mut out),
        "string" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                if child.kind() != "string_content" {
                    return None;
                }
                push_double_quoted(&script[child.byte_range()], &mut out);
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
        words = &words[1..];
        let mut after_dash = false;
        while let Some(&node) = words.first() {
            let Some(word) = decode_static(script, node) else {
                return words;
            };
            if !after_dash && word == "--" {
                after_dash = true;
                words = &words[1..];
            } else if !after_dash
                && is_env
                && matches!(word.as_str(), "-u" | "--unset" | "-S" | "--split-string")
            {
                words = &words[words.len().min(2)..];
            } else if (!after_dash && word.starts_with('-'))
                || (is_env && word.contains('=') && !word.starts_with('='))
            {
                words = &words[1..];
            } else {
                break;
            }
        }
    }
}
