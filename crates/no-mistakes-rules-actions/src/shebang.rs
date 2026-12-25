//! Shared reader for script shebang (`#!`) lines, including `env` options.

use crate::command_lex::words::{split_quoted_words, Whitespace};
use crate::launchers::wrappers::{env_key_value_name, env_split_string};
use crate::launchers::{launcher, Step};
use std::collections::VecDeque;

/// Return the basename of the interpreter invoked by `source`'s first line.
#[must_use]
pub fn interpreter(source: &str) -> Option<String> {
    let header = source.lines().next()?.strip_prefix("#!")?.trim();
    let first = header.split_ascii_whitespace().next()?;
    if !first.starts_with('/') {
        return None;
    }
    let base = basename(first)?;
    if base == "env" {
        let rest = header.strip_prefix(first)?.trim_start();
        let words = split_quoted_words(strip_env_comment(rest), Whitespace::Ascii)?;
        env_interpreter(&words)
    } else {
        Some(base.to_owned())
    }
}

/// Drop an unquoted word-initial `#` comment before quote splitting so an
/// apostrophe inside a shebang comment does not break `env -S` parsing.
fn strip_env_comment(rest: &str) -> &str {
    let mut quote = None;
    let mut escaped = false;
    let mut at_word_start = true;
    for (idx, ch) in rest.char_indices() {
        if escaped {
            escaped = false;
            at_word_start = false;
            continue;
        }
        match quote {
            Some('\'') => {
                if ch == '\'' {
                    quote = None;
                }
            }
            Some('"') => match ch {
                '\\' => escaped = true,
                '"' => quote = None,
                _ => {}
            },
            Some(_) => {}
            None => match ch {
                '\\' => {
                    escaped = true;
                    at_word_start = false;
                }
                '\'' | '"' => {
                    quote = Some(ch);
                    at_word_start = false;
                }
                '#' if at_word_start => return &rest[..idx],
                _ if ch.is_ascii_whitespace() => at_word_start = true,
                _ => at_word_start = false,
            },
        }
    }
    rest
}

fn env_interpreter(words: &[String]) -> Option<String> {
    let env = launcher("env")?;
    let mut queue: VecDeque<&str> = words.iter().map(String::as_str).collect();
    let mut after_double_dash = false;
    while let Some(word) = queue.pop_front() {
        if word.is_empty() {
            continue;
        }
        if after_double_dash {
            if env_key_value_name(word).is_some() {
                continue;
            }
            return basename(word).map(str::to_owned);
        }
        if word == "--" {
            after_double_dash = true;
            continue;
        }
        if let Some((_, attached)) = env_split_string(word) {
            if let Some(rest) = attached.filter(|s| !s.is_empty()) {
                queue.push_front(rest);
            }
            continue;
        }
        if env_key_value_name(word).is_some() {
            after_double_dash = true;
            continue;
        }
        match env.step(word) {
            Step::Option(1) => {}
            Step::Option(_) => {
                queue.pop_front();
            }
            Step::Command => return basename(word).map(str::to_owned),
            Step::Unknown => return None,
        }
    }
    None
}

fn basename(path: &str) -> Option<&str> {
    path.rsplit('/').next()
}

#[cfg(test)]
mod tests;
