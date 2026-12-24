//! Quote removal for one word.

use super::Word;
use crate::cache_key_policy::shell_bash::{push_ansi_c, push_double_quoted, push_unquoted};
use tree_sitter::Node;

pub(super) fn decode(source: &str, node: Node<'_>, base: usize) -> Word {
    let mut word = Word {
        text: String::new(),
        literal: true,
        offset: base + node.start_byte(),
    };
    decode_into(source, node, &mut word);
    word
}

fn decode_into(source: &str, node: Node<'_>, word: &mut Word) {
    let raw = &source[node.byte_range()];
    match node.kind() {
        "word" | "number" => push_unquoted(raw, &mut word.text),
        "raw_string" => word.text.push_str(raw.trim_matches('\'')),
        "ansi_c_string" => push_ansi_c(raw, &mut word.text),
        "string" => expanded(source, node, inner_range(source, node), word),
        "command_name" | "concatenation" | "translated_string" => {
            for child in node.named_children(&mut node.walk()) {
                decode_into(source, child, word);
            }
        }
        "command_substitution" | "process_substitution" => {
            word.text.push_str("$_");
            word.literal = false;
        }
        "simple_expansion" | "expansion" | "arithmetic_expansion" => {
            word.text.push_str(raw);
            word.literal = false;
        }
        _ => word.text.push_str(raw),
    }
}

/// The bytes between the quotes of a double-quoted string.
fn inner_range(source: &str, node: Node<'_>) -> std::ops::Range<usize> {
    let raw = &source[node.byte_range()];
    let start = node.start_byte() + usize::from(raw.starts_with('"'));
    let end = node.end_byte() - usize::from(raw.len() > 1 && raw.ends_with('"'));
    start..end
}

/// Text in which the shell expands `$` and backticks: a double-quoted string or
/// an unquoted here-document body. The text between expansions is taken from
/// the source, since the grammar leaves some of it outside its child nodes.
pub(super) fn expanded(
    source: &str,
    node: Node<'_>,
    range: std::ops::Range<usize>,
    word: &mut Word,
) {
    let mut at = range.start;
    for child in node.named_children(&mut node.walk()) {
        if matches!(child.kind(), "string_content" | "heredoc_content") {
            continue;
        }
        push_double_quoted(&source[at..child.start_byte()], &mut word.text);
        decode_into(source, child, word);
        at = child.end_byte();
    }
    push_double_quoted(&source[at..range.end], &mut word.text);
}
