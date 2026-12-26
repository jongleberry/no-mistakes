//! Quote removal for one word, expanding `$(echo ...)` and `$(printf ...)`
//! command substitutions when their output can be modeled cleanly.

use super::stdin::{self, StageOutput};
use super::text::push_split_words;
use super::{Text, Word};
use crate::shell_escapes::{ansi_c, double_quoted, unquoted};
use std::ops::Range;
use tree_sitter::Node;

pub(super) fn decode(source: &Text, node: Node<'_>) -> Word {
    let mut unread = Vec::new();
    decode_with_unread(source, node, usize::MAX, false, &mut unread)
}

pub(super) fn decode_command(
    source: &Text,
    nodes: &[Node<'_>],
    depth: usize,
    ifs_modified: bool,
) -> (Vec<Word>, Vec<Text>) {
    let (mut words, mut unread) = (Vec::new(), Vec::new());
    for &node in nodes {
        if node.kind() == "command_substitution" && depth <= 8 {
            let sub = read_substitution(source, node, depth, ifs_modified, &mut unread);
            if let Some(text) = sub {
                if !ifs_modified || !text.has_ascii_whitespace() {
                    push_split_words(&text, &mut words);
                    continue;
                }
                unread.push(text);
            }
            push_sub_placeholder(source, node, &mut words);
            continue;
        }
        words.push(decode_with_unread(
            source,
            node,
            depth,
            ifs_modified,
            &mut unread,
        ));
    }
    (words, unread)
}

fn push_sub_placeholder(source: &Text, node: Node<'_>, words: &mut Vec<Word>) {
    let offset = source.offset(node.start_byte());
    let mut word = Word {
        value: Text::default(),
        literal: false,
        splits: true,
        offset,
    };
    push_placeholder(&mut word, offset);
    words.push(word);
}

fn read_substitution(
    source: &Text,
    node: Node<'_>,
    depth: usize,
    ifs_modified: bool,
    unread: &mut Vec<Text>,
) -> Option<Text> {
    match stdin::substitution_stdout(source, node, depth + 1, ifs_modified) {
        StageOutput::Parsed(text) => Some(text),
        StageOutput::Unread(text) => {
            unread.push(text);
            None
        }
        StageOutput::None if stdin::contains_printer(source, node) => {
            unread.push(source.slice(node.byte_range()));
            None
        }
        StageOutput::Suppressed | StageOutput::None => None,
    }
}

fn decode_with_unread(
    source: &Text,
    node: Node<'_>,
    depth: usize,
    ifs_modified: bool,
    unread: &mut Vec<Text>,
) -> Word {
    let mut word = Word {
        value: Text::default(),
        literal: true,
        splits: splits(source, node),
        offset: source.offset(node.start_byte()),
    };
    decode_into(source, node, depth, ifs_modified, unread, &mut word);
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

fn decode_into(
    source: &Text,
    node: Node<'_>,
    depth: usize,
    ifs_modified: bool,
    unread: &mut Vec<Text>,
    word: &mut Word,
) {
    let range = node.byte_range();
    let raw = &source.text[range.clone()];
    match node.kind() {
        "word" | "number" => word.value.push_unescaped(source, range, unquoted),
        "raw_string" => {
            let quotes = raw.len() - raw.trim_start_matches('\'').len();
            let start = range.start + quotes;
            word.value
                .push_from(source, start..start + raw.trim_matches('\'').len());
        }
        "ansi_c_string" => word.value.push_unescaped(source, range, ansi_c),
        "string" => expanded_with_unread(
            source,
            node,
            inner_range(source, node),
            depth,
            ifs_modified,
            unread,
            word,
        ),
        "command_name" | "concatenation" | "translated_string" => {
            for child in node.named_children(&mut node.walk()) {
                decode_into(source, child, depth, ifs_modified, unread, word);
            }
        }
        "command_substitution" if depth <= 8 => {
            match read_substitution(source, node, depth, ifs_modified, unread) {
                Some(text) => word.value.push_text(&text),
                None => push_placeholder(word, source.offset(range.start)),
            }
            word.literal = false;
        }
        "command_substitution" | "process_substitution" => {
            push_placeholder(word, source.offset(range.start));
            word.literal = false;
        }
        "simple_expansion" | "expansion" | "arithmetic_expansion" => {
            word.value.push_from(source, range);
            word.literal = false;
        }
        _ => word.value.push_from(source, range),
    }
}

fn push_placeholder(word: &mut Word, at: usize) {
    word.value.push('$', at);
    word.value.push('_', at);
}

/// The bytes between the quotes of a double-quoted string.
fn inner_range(source: &Text, node: Node<'_>) -> Range<usize> {
    let raw = &source.text[node.byte_range()];
    let start = node.start_byte() + usize::from(raw.starts_with('"'));
    let end = node.end_byte() - usize::from(raw.len() > 1 && raw.ends_with('"'));
    start..end
}

/// Text in which the shell expands `$` and backticks: a double-quoted string or
/// an unquoted here-document body.
pub(super) fn expanded(source: &Text, node: Node<'_>, range: Range<usize>, word: &mut Word) {
    let mut unread = Vec::new();
    expanded_with_unread(source, node, range, usize::MAX, false, &mut unread, word);
}

fn expanded_with_unread(
    source: &Text,
    node: Node<'_>,
    range: Range<usize>,
    depth: usize,
    ifs_modified: bool,
    unread: &mut Vec<Text>,
    word: &mut Word,
) {
    let mut at = range.start;
    for child in node.named_children(&mut node.walk()) {
        if matches!(child.kind(), "string_content" | "heredoc_content") {
            continue;
        }
        word.value
            .push_unescaped(source, at..child.start_byte(), double_quoted);
        decode_into(source, child, depth, ifs_modified, unread, word);
        at = child.end_byte();
    }
    word.value
        .push_unescaped(source, at..range.end, double_quoted);
}
