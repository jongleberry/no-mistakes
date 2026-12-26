//! Expansion of bare and inline `$(echo ...)` / `$(printf ...)` command
//! substitutions, recording consumed ranges so producers are not double-counted.

use super::super::stdin::{self, StageOutput};
use super::super::text::push_split_words;
use super::super::{Text, Word};
use super::{decode_with_unread, push_placeholder};
use std::ops::Range;
use tree_sitter::Node;

pub(in crate::shell_commands) fn decode_command(
    source: &Text,
    nodes: &[Node<'_>],
    depth: usize,
    ifs_modified: bool,
    consumed: &mut Vec<Range<usize>>,
) -> (Vec<Word>, Vec<Text>) {
    let (mut words, mut unread) = (Vec::new(), Vec::new());
    for &node in nodes {
        if let Some(sub) = bare_substitution(node).filter(|_| depth <= 8) {
            let output = read_substitution(source, sub, depth, ifs_modified, consumed, &mut unread);
            if let Some(text) = output {
                if !ifs_modified || !text.has_ascii_whitespace() {
                    push_split_words(&text, &mut words);
                    continue;
                }
                unread.push(text);
            }
            push_sub_placeholder(source, sub, &mut words);
            continue;
        }
        words.push(decode_with_unread(
            source,
            node,
            depth,
            ifs_modified,
            consumed,
            &mut unread,
        ));
    }
    (words, unread)
}

fn bare_substitution(node: Node<'_>) -> Option<Node<'_>> {
    if node.kind() == "command_substitution" {
        return Some(node);
    }
    if node.kind() == "command_name" && node.named_child_count() == 1 {
        let child = node.named_child(0)?;
        if child.kind() == "command_substitution" {
            return Some(child);
        }
    }
    None
}

fn push_sub_placeholder(source: &Text, node: Node<'_>, words: &mut Vec<Word>) {
    let offset = source.offset(node.start_byte());
    let end = if node.end_byte() == node.start_byte() {
        offset
    } else {
        source.offset(node.end_byte() - 1) + 1
    };
    let mut word = Word {
        value: Text::default(),
        literal: false,
        splits: true,
        offset,
        span: offset..end,
    };
    push_placeholder(&mut word, offset);
    words.push(word);
}

pub(super) fn read_substitution(
    source: &Text,
    node: Node<'_>,
    depth: usize,
    ifs_modified: bool,
    consumed: &mut Vec<Range<usize>>,
    unread: &mut Vec<Text>,
) -> Option<Text> {
    match stdin::substitution_stdout(source, node, depth + 1, ifs_modified) {
        StageOutput::Parsed(text) => {
            consumed.push(node.byte_range());
            Some(text)
        }
        StageOutput::Unread(text) => {
            consumed.push(node.byte_range());
            unread.push(text);
            None
        }
        StageOutput::None if stdin::contains_printer(source, node) => {
            consumed.push(node.byte_range());
            unread.push(source.slice(node.byte_range()));
            None
        }
        StageOutput::Suppressed => {
            consumed.push(node.byte_range());
            None
        }
        StageOutput::None => None,
    }
}
