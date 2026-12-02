mod segments;
use super::is_dynamic_word;
use crate::codebase::rules::github_actions_download_integrity::words::Word;
use segments::split_dynamic_segments;

pub(super) fn could_be_value_flag(
    word: &Word,
    command_dynamic: bool,
    value_flags: &[String],
) -> bool {
    value_flags
        .iter()
        .any(|flag| dynamic_word_could_match_literal(word, command_dynamic, flag))
}

pub(super) fn is_expanded_word(word: &Word) -> bool {
    word.bare_expansion.is_some() || word.quoted_expansion.is_some() || word.expansion_may_split
}

pub(super) fn literal_equals(slice: &str, word: &Word, expected: &str) -> bool {
    slice == expected
        && !slice.contains("${{")
        && (!is_expanded_word(word) || split_dynamic_segments(slice).len() <= 1)
}

pub(super) fn possible_terminator(word: &Word, command_dynamic: bool) -> Option<(String, usize)> {
    (word.expansion_may_split || dynamic_word_could_match_literal(word, command_dynamic, "--"))
        .then(|| (word.text.clone(), word.line))
}

pub(super) fn dynamic_word_could_match_literal(
    word: &Word,
    command_dynamic: bool,
    target: &str,
) -> bool {
    dynamic_str_could_match_literal(&word.text, word, command_dynamic, target)
}

pub(super) fn dynamic_str_could_match_literal(
    value: &str,
    word: &Word,
    command_dynamic: bool,
    target: &str,
) -> bool {
    if !is_dynamic_word(word, command_dynamic) {
        return false;
    }
    let parts = split_dynamic_segments(value);
    if parts.len() <= 1 {
        return false;
    }
    let Some(rest) = target.strip_prefix(parts[0]) else {
        return false;
    };
    let Some(mut rest) = rest.strip_suffix(parts[parts.len() - 1]) else {
        return false;
    };
    for mid in &parts[1..parts.len() - 1] {
        let Some(pos) = rest.find(mid) else {
            return false;
        };
        rest = &rest[pos + mid.len()..];
    }
    true
}

pub(super) fn first_value_field_may_be_empty(
    value: &str,
    word: &Word,
    command_dynamic: bool,
) -> bool {
    if !is_dynamic_word(word, command_dynamic) {
        return false;
    }
    let parts = split_dynamic_segments(value);
    parts.len() > 1
        && (parts.iter().all(|part| part.is_empty())
            || (word.expansion_may_split && parts[0].is_empty()))
}

pub(super) fn dynamic_word_could_start_with(
    word: &Word,
    command_dynamic: bool,
    target: &str,
) -> bool {
    if !is_dynamic_word(word, command_dynamic) {
        return false;
    }
    let parts = split_dynamic_segments(&word.text);
    parts.len() > 1 && (parts[0].starts_with(target) || target.starts_with(parts[0]))
}
