//! Shared reader for script shebang (`#!`) lines, including `env` options.

use crate::command_lex::words::{split_quoted_words, Whitespace};
use crate::launchers::wrappers::env_split_string;
use crate::launchers::{launcher, Step};
use std::collections::VecDeque;

/// Return the basename of the interpreter invoked by `source`'s first line.
#[must_use]
pub fn interpreter(source: &str) -> Option<String> {
    let header = source.lines().next()?.strip_prefix("#!")?.trim();
    let words = split_quoted_words(header, Whitespace::Ascii)?;
    let first = words.first()?;
    if !first.starts_with('/') {
        return None;
    }
    let base = basename(first)?;
    if base == "env" {
        env_interpreter(&words[1..])
    } else {
        Some(base.to_owned())
    }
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
            if is_env_assignment(word) {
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
        if is_env_assignment(word) {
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

fn is_env_assignment(word: &str) -> bool {
    word.split_once('=')
        .is_some_and(|(name, _)| !name.is_empty() && !name.starts_with('-'))
}

fn basename(path: &str) -> Option<&str> {
    path.rsplit('/').next()
}

#[cfg(test)]
mod tests;
