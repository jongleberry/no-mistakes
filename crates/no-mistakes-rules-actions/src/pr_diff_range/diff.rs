use super::checkout::CheckoutState;
use super::revisions::{classify_token, Revision};
use crate::shell_words::{commands, Word};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Form {
    TwoDot,
    ThreeDot,
    Args,
}

pub(super) struct Range {
    pub(super) line: usize,
    pub(super) left: Revision,
    pub(super) right: Revision,
    pub(super) form: Form,
}

const LEADING: &[&str] = &[
    "do", "then", "else", "elif", "if", "!", "{", "(", "time", "sudo", "command", "env", "nohup",
    "exec",
];

/// Flags of `git diff` that take the next word as a value. A command using
/// one is not judged because its positional words are ambiguous.
const VALUE_FLAGS: &[&str] = &[
    "-U",
    "-O",
    "-S",
    "-G",
    "-l",
    "--output",
    "--unified",
    "--diff-algorithm",
    "--line-prefix",
    "--src-prefix",
    "--dst-prefix",
    "--stat-width",
    "--inter-hunk-context",
];

pub(super) struct Script<'a> {
    pub source: &'a str,
    pub commands: Vec<Vec<Word>>,
    pub exprs: Vec<String>,
}

impl<'a> Script<'a> {
    pub(super) fn new(source: &'a str, bourne: bool) -> Self {
        let (text, exprs) = super::exprs::extract(source);
        let commands = crate::shell_commands::steps::step_commands(&text, bourne)
            .map(|parsed| parsed.calls.into_iter().map(|(_, words)| words).collect())
            .unwrap_or_else(|| fallback(&text));
        Self {
            source,
            commands,
            exprs,
        }
    }
}

// Only the fallback has substitution delimiters attached to its words.
// The tree already supplies one argument per word, including quoted spaces.
fn fallback(text: &str) -> Vec<Vec<Word>> {
    commands(text)
        .commands
        .into_iter()
        .filter_map(|command| {
            let mut words: Vec<_> = command
                .iter()
                .flat_map(|word| {
                    word.text.split_whitespace().map(|piece| Word {
                        text: piece.trim_end_matches([')', '`']).to_string(),
                        ..word.clone()
                    })
                })
                .collect();
            let first = &mut words.first_mut()?.text;
            *first = first
                .rsplit("$(")
                .next()?
                .trim_start_matches(['`', '('])
                .to_string();
            Some(words)
        })
        .collect()
}

pub(super) fn ranges(
    script: &Script<'_>,
    env: &BTreeMap<String, String>,
    checkout: CheckoutState,
) -> Vec<Range> {
    script
        .commands
        .iter()
        .filter_map(|command| range(command, &script.exprs, env, checkout))
        .collect()
}

fn range(
    command: &[Word],
    exprs: &[String],
    env: &BTreeMap<String, String>,
    checkout: CheckoutState,
) -> Option<Range> {
    let words: Vec<_> = command.iter().map(|word| word.text.as_str()).collect();
    let mut index = 0;
    while index < words.len() && is_leading(words[index]) {
        index += 1;
    }
    if words.get(index)?.rsplit('/').next() != Some("git") {
        return None;
    }
    index += 1;
    while index < words.len() && words[index].starts_with('-') {
        let skip = matches!(
            words[index],
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace"
        );
        index += 1 + usize::from(skip);
    }
    if *words.get(index)? != "diff" {
        return None;
    }
    let mut positional = Vec::new();
    for &word in &words[index + 1..] {
        if word == "--" {
            break;
        }
        if VALUE_FLAGS.contains(&word) {
            return None;
        }
        if !word.starts_with('-') {
            positional.push(word);
        }
    }
    let (left, right, form) = match positional.as_slice() {
        [one] => one
            .split_once("...")
            .map(|(a, b)| (a, b, Form::ThreeDot))
            .or_else(|| one.split_once("..").map(|(a, b)| (a, b, Form::TwoDot)))?,
        [a, b] if !a.contains("..") && !b.contains("..") => (*a, *b, Form::Args),
        _ => return None,
    };
    Some(Range {
        line: command[0].line,
        left: classify_token(left, exprs, env, checkout),
        right: classify_token(right, exprs, env, checkout),
        form,
    })
}

fn is_leading(text: &str) -> bool {
    LEADING.contains(&text)
        || text.split_once('=').is_some_and(|(name, _)| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|ch| ch == '_' || ch.is_ascii_alphanumeric())
        })
}
