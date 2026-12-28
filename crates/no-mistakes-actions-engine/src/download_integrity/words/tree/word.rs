use super::Walker;
use crate::download_integrity::words::scan::is_braced_variadic;
use crate::download_integrity::words::Word;
use crate::shell_escapes::{push_ansi_c, push_unquoted};
use tree_sitter::Node;

mod assign;
mod quotes;
use quotes::{decode_double_string, mark_kept, record_opaque_expansions, split_leading_trivia};
pub(super) use quotes::{substitution_body, substitution_body_quoted};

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

pub(super) fn decode_into(
    walker: &mut Walker<'_>,
    node: Node<'_>,
    quoting: Option<char>,
    word: &mut Word,
    cmd_dynamic: &mut bool,
) {
    let range = node.byte_range();
    let raw = &walker.script[range.clone()];
    word.quotes.empty_fragment |= matches!(raw, "''" | "\"\"" | "$''");
    match node.kind() {
        "command_name" | "translated_string" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                decode_into(walker, child, quoting, word, cmd_dynamic);
            }
        }
        "concatenation" => {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.is_named() {
                    decode_into(walker, child, quoting, word, cmd_dynamic);
                } else {
                    word.text.push_str(&walker.script[child.byte_range()]);
                }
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
        "variable_assignment" => {
            assign::decode_assignment(walker, node, quoting, word, cmd_dynamic);
        }
        "simple_expansion" | "expansion" => {
            decode_expansion(walker, node, raw, quoting, word, cmd_dynamic);
        }
        "command_substitution" => {
            let raw = split_leading_trivia(raw, quoting, word, &['$', '`']);
            if quoting.is_none() {
                word.quotes.substitution_bytes += raw.len();
            }
            push_dynamic_expansion(word, raw, quoting, cmd_dynamic);
            walker.record_substitution_quoted(node, false, quoting == Some('"'));
        }
        "process_substitution" => {
            let raw = split_leading_trivia(raw, quoting, word, &['<', '>']);
            let mut ignored = false;
            push_dynamic_expansion(word, raw, quoting, &mut ignored);
            walker.record_substitution(node, true);
        }
        "arithmetic_expansion" => {
            let raw = split_leading_trivia(raw, quoting, word, &['$']);
            push_dynamic_expansion(word, raw, quoting, cmd_dynamic);
            walker.walk_nested(node);
        }
        "regex" | "extglob_pattern" => {
            let at = word.text.len();
            word.text.push_str(raw);
            record_opaque_expansions(raw, at, word, cmd_dynamic);
            walker.walk_nested(node);
        }
        _ => {
            word.text.push_str(raw);
            walker.walk_nested(node);
        }
    }
}

fn decode_expansion(
    walker: &mut Walker<'_>,
    node: Node<'_>,
    raw: &str,
    quoting: Option<char>,
    word: &mut Word,
    cmd_dynamic: &mut bool,
) {
    let raw = split_leading_trivia(raw, quoting, word, &['$']);
    let at = word.text.len();
    let simple = is_simple_expansion(raw);
    let braced = node.kind() == "expansion";
    let variadic = walker.quoted_variadics
        && quoting == Some('"')
        && (raw == "$@" || (braced && is_braced_variadic(raw, &word.text[..at])));
    word.text.push_str(raw);
    if simple || braced || quoting == Some('"') {
        word.parameter_expansions.push((at, raw.len()));
    } else if matches!(raw, "$*" | "$@" | "$!") {
        word.quotes.substitution_bytes += raw.len();
    }
    word.quotes.expansion(quoting);
    if quoting.is_none() {
        word.expansion_may_split = true;
        if simple {
            word.bare_expansion = word.bare_expansion.or(Some((at, raw.len())));
        }
        *cmd_dynamic |= braced;
    } else {
        word.expansion_may_split |= variadic;
        word.quoted_expansion = word.quoted_expansion.or(Some((at, raw.len())));
        *cmd_dynamic |= braced && !simple;
    }
    walker.walk_nested(node);
}

fn push_dynamic_expansion(
    word: &mut Word,
    raw: &str,
    quoting: Option<char>,
    cmd_dynamic: &mut bool,
) {
    let at = word.text.len();
    word.text.push_str(raw);
    word.quotes.expansion(quoting);
    *cmd_dynamic = true;
    if quoting.is_none() {
        word.expansion_may_split = true;
    } else {
        word.quoted_expansion = word.quoted_expansion.or(Some((at, raw.len())));
    }
}

fn is_simple_expansion(raw: &str) -> bool {
    raw.strip_prefix('$').is_some_and(|rest| {
        let name = rest
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .unwrap_or(rest);
        !name.is_empty()
            && name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    })
}

pub(super) fn plain_word(script: &str, node: Node<'_>) -> Word {
    plain_word_text(&script[node.byte_range()], node.start_position().row + 1)
}

pub(super) fn plain_word_text(text: &str, line: usize) -> Word {
    Word {
        text: text.to_owned(),
        line,
        expansion_may_split: false,
        quoted_expansion: None,
        bare_expansion: None,
        parameter_expansions: Vec::new(),
        header: false,
        quotes: Default::default(),
    }
}
