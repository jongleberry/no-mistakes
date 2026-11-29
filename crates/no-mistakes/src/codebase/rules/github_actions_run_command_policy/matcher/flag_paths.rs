use super::args::{takes_value, ArgMatch};
use super::dynamic_match::{could_be_value_flag, possible_terminator};
use super::flag_match::match_at;
use crate::codebase::rules::github_actions_download_integrity::words::Word;
use crate::codebase::rules::github_actions_run_command_policy::options::ArgMatcher;

pub(super) fn match_flags(
    args: &[&Word],
    matcher: &ArgMatcher,
    value_flags: &[String],
    require_value: bool,
    command_dynamic: bool,
) -> ArgMatch {
    match_flag_paths(args, value_flags, command_dynamic, |_, word, next| {
        match_at(
            word,
            next,
            matcher,
            value_flags,
            require_value,
            command_dynamic,
        )
    })
}

pub(super) fn match_flag_sequence(
    args: &[&Word],
    tokens: &[String],
    value_flags: &[String],
    command_dynamic: bool,
) -> ArgMatch {
    if !sequence_keeps_scanning(tokens, value_flags) {
        return ArgMatch::NotMatched;
    }
    match_flag_paths(args, value_flags, command_dynamic, |index, _, _| {
        args.get(index..index + tokens.len())
            .map_or(ArgMatch::NotMatched, |window| {
                super::sequence::match_token_window(window, tokens, command_dynamic)
            })
    })
}

fn sequence_keeps_scanning(tokens: &[String], value_flags: &[String]) -> bool {
    let mut consuming = false;
    for token in tokens {
        if consuming {
            consuming = false;
        } else if token == "--" {
            return false;
        } else {
            consuming = super::takes_separate_value(token, value_flags);
        }
    }
    true
}

fn match_flag_paths<'a>(
    args: &[&'a Word],
    value_flags: &[String],
    command_dynamic: bool,
    match_start: impl Fn(usize, &'a Word, Option<&'a Word>) -> ArgMatch,
) -> ArgMatch {
    let mut following = Outcome::Missing;
    let mut after_value = Outcome::Missing;
    for (index, &word) in args.iter().enumerate().rev() {
        let current = if word.text == "--" {
            Outcome::Missing
        } else {
            let next = args.get(index + 1).copied();
            let argument = match_start(index, word, next);
            let consumed = next
                .filter(|word| word.expansion_may_split)
                .map_or(after_value, Outcome::Uncertain);
            let mut outcome = if takes_value(&word.text, value_flags) {
                consumed
            } else if could_be_value_flag(word, command_dynamic, value_flags) {
                following.alternative(consumed, word)
            } else {
                following
            };
            if possible_terminator(word, command_dynamic).is_some() {
                outcome = outcome.alternative(Outcome::Missing, word);
            }
            match argument {
                ArgMatch::Matched => Outcome::Present,
                ArgMatch::DynamicValue { token, line } if matches!(outcome, Outcome::Missing) => {
                    let cause = args
                        .get(index + 1)
                        .copied()
                        .filter(|next| next.line == line && next.text == token)
                        .unwrap_or(word);
                    Outcome::Uncertain(cause)
                }
                _ => outcome,
            }
        };
        after_value = following;
        following = current;
    }
    match following {
        Outcome::Present => ArgMatch::Matched,
        Outcome::Missing => ArgMatch::NotMatched,
        Outcome::Uncertain(word) => ArgMatch::DynamicValue {
            token: word.text.clone(),
            line: word.line,
        },
    }
}

#[derive(Clone, Copy)]
enum Outcome<'a> {
    Present,
    Missing,
    Uncertain(&'a Word),
}

impl<'a> Outcome<'a> {
    fn alternative(self, other: Self, word: &'a Word) -> Self {
        match (self, other) {
            (Self::Present, Self::Present) => Self::Present,
            (Self::Missing, Self::Missing) => Self::Missing,
            _ => Self::Uncertain(word),
        }
    }
}
