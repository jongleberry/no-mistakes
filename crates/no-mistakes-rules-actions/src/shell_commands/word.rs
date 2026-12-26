//! Quote removal for one word.

use super::{Text, Word};
use crate::shell_escapes::{ansi_c, double_quoted, unquoted};
use std::ops::Range;
use tree_sitter::Node;

pub(super) fn decode(source: &Text, node: Node<'_>) -> Word {
    let start = source.offset(node.start_byte());
    let end = if node.end_byte() == node.start_byte() {
        start
    } else {
        source.offset(node.end_byte() - 1) + 1
    };
    let mut word = Word {
        value: Text::default(),
        literal: true,
        splits: splits(source, node),
        offset: start,
        span: start..end,
    };
    decode_into(source, node, &mut word);
    word
}

/// An unquoted expansion, or a quoted list such as `"${OPTS[@]}"`.
fn splits(source: &Text, node: Node<'_>) -> bool {
    let unquoted = |node: Node<'_>| matches!(node.kind(), "simple_expansion" | "expansion");
    let raw = &source.text[node.byte_range()];
    unquoted(node)
        || (node.kind() == "concatenation" && node.named_children(&mut node.walk()).any(unquoted))
        || raw.contains("[@]")
        || raw.contains("$@")
}

fn decode_into(source: &Text, node: Node<'_>, word: &mut Word) {
    let range = node.byte_range();
    let raw = &source.text[range.clone()];
    match node.kind() {
        "word" | "number" => word.value.push_unescaped(source, range, unquoted),
        "raw_string" => {
            let quotes = raw.len() - raw.trim_start_matches('\'').len();
            let start = range.start + quotes;
            let end = start + raw.trim_matches('\'').len();
            word.value.push_from(source, start..end);
        }
        "ansi_c_string" => word.value.push_unescaped(source, range, ansi_c),
        "string" => expanded(source, node, inner_range(source, node), word),
        "command_name" | "concatenation" | "translated_string" => {
            for child in node.named_children(&mut node.walk()) {
                decode_into(source, child, word);
            }
        }
        "command_substitution" | "process_substitution" => {
            let at = source.offset(range.start);
            word.value.push('$', at);
            word.value.push('_', at);
            word.literal = false;
        }
        "simple_expansion" | "expansion" | "arithmetic_expansion" => {
            word.value.push_from(source, range);
            word.literal = false;
        }
        _ => word.value.push_from(source, range),
    }
}

/// The bytes between the quotes of a double-quoted string.
fn inner_range(source: &Text, node: Node<'_>) -> Range<usize> {
    let raw = &source.text[node.byte_range()];
    let start = node.start_byte() + usize::from(raw.starts_with('"'));
    let end = node.end_byte() - usize::from(raw.len() > 1 && raw.ends_with('"'));
    start..end
}

/// Text in which the shell expands `$` and backticks: a double-quoted string or
/// an unquoted here-document body. The text between expansions is taken from
/// the source, since the grammar leaves some of it outside its child nodes.
pub(super) fn expanded(source: &Text, node: Node<'_>, range: Range<usize>, word: &mut Word) {
    let mut at = range.start;
    for child in node.named_children(&mut node.walk()) {
        if matches!(child.kind(), "string_content" | "heredoc_content") {
            continue;
        }
        let gap = at..child.start_byte();
        word.value.push_unescaped(source, gap, double_quoted);
        decode_into(source, child, word);
        at = child.end_byte();
    }
    let rest = at..range.end;
    word.value.push_unescaped(source, rest, double_quoted);
}
