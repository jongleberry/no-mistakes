use super::Walker;
use crate::download_integrity::words::Word;
use crate::shell_escapes::{push_ansi_c, push_unquoted};
use tree_sitter::Node;

pub(super) fn decode(walker: &mut Walker<'_>, node: Node<'_>, cmd_dynamic: &mut bool) -> Word {
    let mut word = Word {
        text: String::new(),
        line: node.start_position().row + 1,
        expansion_may_split: false,
        quoted_expansion: None,
        bare_expansion: None,
        parameter_expansions: Vec::new(),
        header: false,
        quotes: Default::default(),
    };
    decode_into(walker, node, None, &mut word, cmd_dynamic);
    word
}

fn decode_into(
    walker: &mut Walker<'_>,
    node: Node<'_>,
    quoting: Option<char>,
    word: &mut Word,
    cmd_dynamic: &mut bool,
) {
    let range = node.byte_range();
    let raw = &walker.script[range.clone()];
    match node.kind() {
        "command_name" | "concatenation" | "translated_string" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                decode_into(walker, child, quoting, word, cmd_dynamic);
            }
        }
        "word" | "number" => {
            push_unquoted(raw, &mut word.text);
            if raw.contains("${{") {
                mark_kept(word, '\'', raw);
            }
        }
        "raw_string" => {
            let inner = raw
                .strip_prefix('\'')
                .and_then(|rest| rest.strip_suffix('\''))
                .unwrap_or(raw);
            word.text.push_str(inner);
            if inner.contains("${{") {
                mark_kept(word, '\'', inner);
            }
        }
        "ansi_c_string" => {
            push_ansi_c(raw, &mut word.text);
            if raw.contains("${{") {
                mark_kept(word, '\'', raw);
            }
        }
        "string" => decode_double_string(walker, node, word, cmd_dynamic),
        "simple_expansion" | "expansion" => {
            let at = word.text.len();
            let simple = is_simple_expansion(raw);
            word.text.push_str(raw);
            word.parameter_expansions.push((at, raw.len()));
            word.quotes.expansion(quoting);
            if quoting.is_none() {
                word.expansion_may_split = true;
                word.bare_expansion = word.bare_expansion.or(Some((at, raw.len())));
                *cmd_dynamic = true;
            } else {
                word.quoted_expansion = word.quoted_expansion.or(Some((at, raw.len())));
                if node.kind() == "expansion" && !simple {
                    *cmd_dynamic = true;
                }
            }
            walker.walk_nested(node);
        }
        "command_substitution" | "process_substitution" => {
            let at = word.text.len();
            word.text.push_str(raw);
            word.quotes.expansion(quoting);
            *cmd_dynamic = true;
            if quoting.is_none() {
                word.expansion_may_split = true;
            } else {
                word.quoted_expansion = word.quoted_expansion.or(Some((at, raw.len())));
            }
            walker.record_substitution(node, node.kind() == "process_substitution");
        }
        "arithmetic_expansion" => {
            let at = word.text.len();
            word.text.push_str(raw);
            word.quotes.expansion(quoting);
            *cmd_dynamic = true;
            if quoting.is_none() {
                word.expansion_may_split = true;
            } else {
                word.quoted_expansion = word.quoted_expansion.or(Some((at, raw.len())));
            }
            walker.walk_nested(node);
        }
        _ => {
            word.text.push_str(raw);
            walker.walk_nested(node);
        }
    }
}

fn decode_double_string(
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

fn mark_kept(word: &mut Word, quote: char, text: &str) {
    let chars: Vec<char> = text.chars().collect();
    for i in 0..chars.len() {
        word.quotes.kept(quote, &chars, i);
    }
}

fn is_simple_expansion(raw: &str) -> bool {
    let Some(rest) = raw.strip_prefix('$') else {
        return false;
    };
    let Some(inner) = rest.strip_prefix('{').and_then(|s| s.strip_suffix('}')) else {
        return !rest.is_empty()
            && rest
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
    };
    !inner.is_empty()
        && inner
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}
