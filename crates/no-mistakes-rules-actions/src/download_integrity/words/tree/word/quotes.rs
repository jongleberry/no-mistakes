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

/// Copies any text the grammar left before an expansion into `word` and
/// returns the expansion itself.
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
        if chars[i..].starts_with(&['$', '{', '{']) {
            if let Some(close) = chars[i + 3..]
                .windows(2)
                .position(|pair| pair == ['}', '}'])
            {
                let end = i + 3 + close + 2;
                word.quotes.expansion(Some('"'));
                word.text.extend(&chars[i..end]);
                i = end;
                continue;
            }
        }
        let ch = chars[i];
        if ch == '\\' && matches!(chars.get(i + 1), Some('"' | '\\' | '$' | '`')) {
            word.quotes.mark_double_escaped();
        }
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

pub(in crate::download_integrity::words::tree) fn substitution_body_quoted(
    raw: &str,
    dquote: bool,
) -> Option<String> {
    let raw = raw.trim_start();
    if dquote && raw.starts_with('`') && raw.ends_with('`') && raw.len() >= 2 {
        let chars: Vec<char> = raw[1..raw.len() - 1].chars().collect();
        return Some(crate::download_integrity::words::shell_syntax::unescape_quoted(&chars));
    }
    substitution_body(raw)
}

pub(in crate::download_integrity::words::tree) fn substitution_body(raw: &str) -> Option<String> {
    if raw.starts_with('`') {
        let chars: Vec<char> = raw.chars().collect();
        return crate::download_integrity::words::next_substitution(&chars, 0)
            .filter(|sub| sub.closed)
            .map(|sub| sub.body);
    }
    raw.strip_prefix("$(")
        .or_else(|| raw.strip_prefix("<("))
        .or_else(|| raw.strip_prefix(">("))
        .and_then(|rest| rest.strip_suffix(')'))
        .map(str::to_owned)
}

/// Records `$name` and `${...}` references inside opaque grammar tokens such
/// as `regex` and `extglob_pattern`, skipping backslash-escaped `$`.
pub(super) fn record_opaque_expansions(
    raw: &str,
    base: usize,
    word: &mut Word,
    cmd_dynamic: &mut bool,
) {
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i = (i + 2).min(bytes.len());
            continue;
        }
        if bytes[i] == b'$' {
            if let Some(&next) = bytes.get(i + 1) {
                if next == b'{' && bytes.get(i + 2) != Some(&b'{') {
                    let mut j = i + 2;
                    let mut depth = 1usize;
                    while j < bytes.len() && depth > 0 {
                        if bytes[j] == b'\\' {
                            j = (j + 2).min(bytes.len());
                            continue;
                        }
                        if bytes[j] == b'{' {
                            depth += 1;
                        } else if bytes[j] == b'}' {
                            depth -= 1;
                        }
                        j += 1;
                    }
                    if depth == 0 {
                        word.parameter_expansions.push((base + i, j - i));
                        *cmd_dynamic = true;
                        i = j;
                        continue;
                    }
                } else if next.is_ascii_alphabetic() || next == b'_' {
                    let mut j = i + 2;
                    while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_')
                    {
                        j += 1;
                    }
                    word.parameter_expansions.push((base + i, j - i));
                    i = j;
                    continue;
                }
            }
        }
        i += 1;
    }
}
