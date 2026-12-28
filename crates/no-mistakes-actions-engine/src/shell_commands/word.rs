//! Quote removal for one word, expanding `$(echo ...)` and `$(printf ...)`
//! command substitutions when their output can be modeled cleanly.

mod subst;

use super::{Text, Word};
use crate::shell_escapes::{ansi_c, double_quoted, unquoted};
use std::ops::Range;
pub(super) use subst::decode_command;
use tree_sitter::Node;

struct DecodeCtx<'a> {
    source: &'a Text,
    depth: usize,
    ifs_modified: bool,
    consumed: &'a mut Vec<Range<usize>>,
    unread: &'a mut Vec<Text>,
}

pub(super) fn decode(source: &Text, node: Node<'_>) -> Word {
    let mut consumed = Vec::new();
    let mut unread = Vec::new();
    decode_with_unread(source, node, usize::MAX, false, &mut consumed, &mut unread)
}

pub(super) fn decode_expanded(
    source: &Text,
    node: Node<'_>,
    depth: usize,
    ifs_modified: bool,
    consumed: &mut Vec<Range<usize>>,
) -> (Word, Vec<Text>) {
    let mut unread = Vec::new();
    let word = decode_with_unread(source, node, depth, ifs_modified, consumed, &mut unread);
    (word, unread)
}

fn decode_with_unread(
    source: &Text,
    node: Node<'_>,
    depth: usize,
    ifs_modified: bool,
    consumed: &mut Vec<Range<usize>>,
    unread: &mut Vec<Text>,
) -> Word {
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
    let mut ctx = DecodeCtx {
        source,
        depth,
        ifs_modified,
        consumed,
        unread,
    };
    decode_into(&mut ctx, node, &mut word);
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

fn decode_into(ctx: &mut DecodeCtx<'_>, node: Node<'_>, word: &mut Word) {
    let range = node.byte_range();
    let raw = &ctx.source.text[range.clone()];
    match node.kind() {
        "word" | "number" => word.value.push_unescaped(ctx.source, range, unquoted),
        "raw_string" => {
            let quotes = raw.len() - raw.trim_start_matches('\'').len();
            let start = range.start + quotes;
            word.value
                .push_from(ctx.source, start..start + raw.trim_matches('\'').len());
        }
        "ansi_c_string" => word.value.push_unescaped(ctx.source, range, ansi_c),
        "string" => expanded_with_unread(ctx, node, inner_range(ctx.source, node), word),
        "command_name" | "concatenation" | "translated_string" => {
            for child in node.named_children(&mut node.walk()) {
                decode_into(ctx, child, word);
            }
        }
        "command_substitution" if ctx.depth <= 8 => {
            match subst::read_substitution(
                ctx.source,
                node,
                ctx.depth,
                ctx.ifs_modified,
                ctx.consumed,
                ctx.unread,
            ) {
                Some(text) => word.value.push_text(&text),
                None => push_placeholder(word, ctx.source.offset(range.start)),
            }
            word.literal = false;
        }
        "command_substitution" | "process_substitution" => {
            push_placeholder(word, ctx.source.offset(range.start));
            word.literal = false;
        }
        "simple_expansion" | "expansion" | "arithmetic_expansion" => {
            word.value.push_from(ctx.source, range);
            word.literal = false;
        }
        _ => word.value.push_from(ctx.source, range),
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
pub(super) fn expanded_with_depth(
    source: &Text,
    node: Node<'_>,
    range: Range<usize>,
    depth: usize,
    ifs_modified: bool,
    consumed: &mut Vec<Range<usize>>,
    word: &mut Word,
) -> Vec<Text> {
    let mut unread = Vec::new();
    let mut ctx = DecodeCtx {
        source,
        depth,
        ifs_modified,
        consumed,
        unread: &mut unread,
    };
    expanded_with_unread(&mut ctx, node, range, word);
    unread
}

fn expanded_with_unread(
    ctx: &mut DecodeCtx<'_>,
    node: Node<'_>,
    range: Range<usize>,
    word: &mut Word,
) {
    let mut at = range.start;
    for child in node.named_children(&mut node.walk()) {
        if matches!(child.kind(), "string_content" | "heredoc_content") {
            continue;
        }
        word.value
            .push_unescaped(ctx.source, at..child.start_byte(), double_quoted);
        decode_into(ctx, child, word);
        at = child.end_byte();
    }
    word.value
        .push_unescaped(ctx.source, at..range.end, double_quoted);
}
