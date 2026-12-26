//! Docker image references in one shell command.

use crate::launchers::wrappers::{read_wrappers, WrapperOutcome, WrapperWord};
use crate::shell_commands::{Command, Word};
use rustc_hash::FxHashMap;

mod build;
mod operands;

pub(super) struct Reference {
    pub(super) text: String,
    pub(super) offset: usize,
}

pub(super) struct ImageUse {
    pub(super) kind: &'static str,
    pub(super) reference: Reference,
    pub(super) pull_always: bool,
}

pub(super) enum Fact {
    Use(ImageUse),
    Built(Vec<Reference>),
    Unknown { option: String, offset: usize },
}

pub(super) fn facts(command: &Command, script: &str, env: &FxHashMap<String, String>) -> Vec<Fact> {
    if command.prints_arguments() {
        return Vec::new();
    }
    let words = &command.words;
    let wrapper_words: Vec<_> = words
        .iter()
        .map(|word| WrapperWord {
            text: word.text(),
            dynamic: !word.literal,
            may_split: false,
        })
        .collect();
    let mut index = match read_wrappers(&wrapper_words) {
        WrapperOutcome::Command(wrapped) => wrapped.command_index,
        WrapperOutcome::NoCommand => return Vec::new(),
        WrapperOutcome::Unread(unread) => {
            let hides_docker = words
                .iter()
                .skip(unread.token_index + 1)
                .any(|word| word.literal && word.base_name() == "docker");
            return if hides_docker {
                vec![unknown(words, unread.token_index)]
            } else {
                Vec::new()
            };
        }
    };
    if !words
        .get(index)
        .is_some_and(|word| word.literal && word.base_name() == "docker")
    {
        return Vec::new();
    }
    index += 1;
    let mut index = match skip_globals(words, index) {
        Ok(index) => index,
        Err(index) => return vec![unknown(words, index)],
    };
    if matches!(
        words.get(index).map(Word::text),
        Some("container" | "image")
    ) {
        index += 1;
    }
    if words.get(index).is_some_and(|word| !word.literal) {
        return vec![unknown(words, index)];
    }
    match words.get(index).map(Word::text) {
        Some("run" | "create") => operands::run_fact(words, index + 1, script, env),
        Some("pull") => operands::pull_fact(words, index + 1, script, env),
        Some("build") => build::build_fact(words, index + 1, script, true),
        Some("tag") => build::tag_fact(words, index + 1, script),
        Some("buildx") if words.get(index + 1).map(Word::text) == Some("build") => {
            build::build_fact(words, index + 2, script, false)
        }
        _ => Vec::new(),
    }
}

fn skip_globals(words: &[Word], mut index: usize) -> Result<usize, usize> {
    while let Some(word) = words.get(index) {
        let text = word.text();
        if !text.starts_with('-') || text == "-" {
            break;
        }
        if !word.literal {
            return Err(index);
        }
        let (body, inline) = inline_value(text);
        let value = matches!(
            body,
            "-H" | "--host"
                | "--config"
                | "--context"
                | "--log-level"
                | "--tlscacert"
                | "--tlscert"
                | "--tlskey"
        );
        let boolean = matches!(
            body,
            "-D" | "--debug" | "--help" | "-v" | "--version" | "--tls" | "--tlsverify"
        );
        if boolean {
            index += 1;
        } else if value {
            index += if inline.is_some() { 1 } else { 2 };
        } else {
            return Err(index);
        }
    }
    Ok(index.min(words.len()))
}

fn reference(script: &str, word: &Word) -> Reference {
    let raw = script.get(word.span.clone()).unwrap_or(word.text());
    let raw = strip_quotes(raw);
    let text = if raw.contains("${{") {
        raw
    } else {
        word.text()
    };
    Reference {
        text: text.to_owned(),
        offset: word.offset,
    }
}

fn strip_quotes(raw: &str) -> &str {
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 && matches!(bytes[0], b'\'' | b'"') && bytes.last() == bytes.first() {
        &raw[1..raw.len() - 1]
    } else {
        raw
    }
}

fn inline_value(text: &str) -> (&str, Option<&str>) {
    text.split_once('=')
        .map_or((text, None), |(name, value)| (name, Some(value)))
}

fn option_width(takes_value: bool, inline: bool) -> Option<usize> {
    match (takes_value, inline) {
        (false, _) => Some(1),
        (true, true) => Some(1),
        (true, false) => Some(2),
    }
}

fn unknown(words: &[Word], index: usize) -> Fact {
    let word = words.get(index);
    Fact::Unknown {
        option: word.map_or("end of command".to_owned(), |word| word.text().to_owned()),
        offset: word.map_or(0, |word| word.offset),
    }
}
