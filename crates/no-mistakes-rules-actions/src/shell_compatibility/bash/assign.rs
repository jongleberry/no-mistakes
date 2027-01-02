use super::super::lex::{assignment, identifier, skip_ansi_quote_bytes, Word};
use super::case_unset::{extract_derivation, CaseUnsetCtx};
use super::state::{ArrayState, State, UnanalyzableReason};
use crate::command_lex::words::{split_quoted_words, Whitespace};

mod unset;

pub(super) use unset::{forget_unset, quoted_array_expansion};

pub(super) fn remember_array<'a>(
    state: &mut State,
    word: &Word<'a>,
    (name, append): (&'a str, bool),
    declared: bool,
    is_local: bool,
    case_ctx: &mut dyn CaseUnsetCtx,
) {
    let previous = state.arrays.get(name).copied().or_else(|| {
        (state.unanalyzable.get(name) == Some(&UnanalyzableReason::ArithmeticWrite))
            .then_some(ArrayState::MaybeEmpty)
    });
    let prev_static = append
        .then(|| state.static_elements.get(name).cloned())
        .flatten();
    let deriv = if word.array_literal.is_none() && !append {
        word.raw
            .split_once('=')
            .filter(|(lhs, _)| identifier(lhs))
            .and_then(|(_, rhs)| {
                let d = extract_derivation(rhs)?;
                if d.0 == name {
                    state
                        .derived_from
                        .get(name)
                        .map(|(orig, ex)| (orig.clone(), *ex && d.1))
                } else {
                    Some(d)
                }
            })
    } else {
        None
    };
    if let Some(literal) = word.array_literal {
        let nonempty = literal
            || word
                .array_copies
                .iter()
                .any(|copy| state.arrays.get(*copy) == Some(&ArrayState::Nonempty))
            || (append && previous == Some(ArrayState::Nonempty));
        let maybe_empty = !nonempty
            && (word.array_dynamic
                || (append && previous != Some(ArrayState::Empty))
                || word
                    .array_copies
                    .iter()
                    .any(|copy| state.arrays.get(*copy) != Some(&ArrayState::Empty)));
        state.write_array(name, nonempty, is_local, append);
        if maybe_empty {
            state.set_known(name, ArrayState::MaybeEmpty);
        }
        if !state.nameref_seen && !state.static_blocked.contains(name) {
            if let Some(items) = word.array_items.as_deref().and_then(decode_static_items) {
                if append {
                    if let Some(mut prev) = prev_static {
                        if prev.len() + items.len() <= 256 {
                            prev.extend(items);
                            state.static_elements.insert(name.to_owned(), prev);
                        }
                    }
                } else {
                    state.static_elements.insert(name.to_owned(), items);
                }
            }
        }
    } else if declared || previous.is_some() {
        state.write_array(name, true, is_local, append);
    } else if is_local {
        state.declare_local(name, false);
    } else {
        state.touch(name);
    }
    case_ctx.invalidate(name);
    if let Some((src, exact)) = deriv {
        state.record_derivation(name, &src, exact);
    }
}
pub(super) fn array_assignment(word: &str) -> Option<(&str, bool)> {
    assignment(word).or_else(|| {
        let open = word.find('[')?;
        let name = &word[..open];
        let mut depth = 0usize;
        for (i, byte) in word
            .bytes()
            .enumerate()
            .skip(open)
            .filter(|_| identifier(name))
        {
            depth = if byte == b'[' {
                depth + 1
            } else if byte == b']' {
                depth - 1
            } else {
                depth
            };
            if depth == 0 {
                let rest = &word[i + 1..];
                let append = rest.starts_with("+=");
                return (i > open + 1 && (append || rest.starts_with('=')))
                    .then_some((name, append));
            }
        }
        None
    })
}

pub(super) fn static_command_name(word: &Word<'_>) -> Option<String> {
    if word.dynamic || has_expansion(word.raw) {
        return None;
    }
    single_word(word.raw)
}

pub(super) fn single_word(raw: &str) -> Option<String> {
    let mut parts = split_quoted_words(raw, Whitespace::Ascii)?;
    (parts.len() == 1).then(|| parts.swap_remove(0))
}

pub(super) fn has_expansion(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    let (mut i, mut double_quoted) = (0, false);
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'\'' if !double_quoted => {
                i += 1;
                while i < bytes.len() && bytes[i] != b'\'' {
                    i += 1;
                }
                i += 1;
            }
            b'"' => {
                double_quoted = !double_quoted;
                i += 1;
            }
            b'$' if !double_quoted && bytes.get(i + 1) == Some(&b'\'') => {
                i = skip_ansi_quote_bytes(bytes, i);
            }
            b'$' | b'`' => return true,
            _ => i += 1,
        }
    }
    false
}
pub(super) fn indexed_name(word: &str) -> Option<&str> {
    let (name, index) = word.strip_suffix(']')?.split_once('[')?;
    (identifier(name) && !index.is_empty() && !index.contains(['[', ']'])).then_some(name)
}

fn decode_static_items(raw_items: &[&str]) -> Option<Vec<String>> {
    raw_items
        .iter()
        .map(|raw| {
            (!has_expansion(raw) && !raw.contains("$'") && !raw.contains('\\'))
                .then(|| single_word(raw))
                .flatten()
        })
        .collect()
}
