use super::{decode_into, Walker, Word};
use tree_sitter::Node;

pub(super) fn decode_double_string(
    walker: &mut Walker<'_>,
    node: Node<'_>,
    word: &mut Word,
    cmd_dynamic: &mut bool,
) {
    let raw = &walker.script[node.byte_range()];
    let start = node.start_byte() + usize::from(raw.starts_with('"'));
    let end = node.end_byte() - usize::from(raw.len() > 1 && raw.ends_with('"'));
    let mut at = start;
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "string_content" {
            continue;
        }
        if child.start_byte() > at {
            push_double_gap(word, &walker.script[at..child.start_byte()]);
        }
        decode_into(walker, child, Some('"'), word, cmd_dynamic);
        at = child.end_byte();
    }
    if end > at {
        push_double_gap(word, &walker.script[at..end]);
    }
}

/// Preserves double-quoted literal text (including `\"`, `\\`, `\$`, `` \` ``)
/// so `Word::script()` and `ScriptQuotes` match `parse_ordered`.
pub(super) fn split_leading_trivia<'a>(
    raw: &'a str,
    quoting: Option<char>,
    word: &mut Word,
    starters: &[char],
) -> &'a str {
    let lead = raw.find(starters).unwrap_or(0);
    if lead > 0 {
        if quoting == Some('"') {
            push_double_gap(word, &raw[..lead]);
        } else {
            word.text.push_str(&raw[..lead]);
        }
    }
    &raw[lead..]
}

fn push_double_gap(word: &mut Word, gap: &str) {
    let chars: Vec<char> = gap.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        word.quotes.kept('"', &chars, i);
        word.text.push(ch);
        i += 1;
    }
}

pub(super) fn mark_kept(word: &mut Word, quote: char, text: &str) {
    let chars: Vec<char> = text.chars().collect();
    for i in 0..chars.len() {
        word.quotes.kept(quote, &chars, i);
    }
}
