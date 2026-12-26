//! Docker image references in one shell command.

use super::env::command_environment;
use crate::launchers::wrappers::{read_wrappers, WrapperOutcome, WrapperWord};
use crate::shell_commands::{Command, Word};
use rustc_hash::FxHashMap;

mod build;
mod globals;
mod operands;

pub(super) fn target_from_environment(env: &FxHashMap<String, String>) -> DockerTarget {
    globals::target_from_environment(env)
}

#[derive(Clone)]
pub(super) enum DockerTarget {
    Default,
    Named(String),
    Unknown,
}

impl DockerTarget {
    fn select(self, option: &str, value: Option<&str>) -> Self {
        let Some(value) = value else {
            return Self::Unknown;
        };
        if value.contains("${{") {
            return Self::Unknown;
        }
        let kind = match option {
            "--context" => "context",
            "--config" => "config",
            _ => "host",
        };
        let prefix = match self {
            Self::Default => String::new(),
            Self::Named(existing) => format!("{existing}\u{1f}"),
            Self::Unknown => return Self::Unknown,
        };
        Self::Named(format!("{prefix}{kind}={value}"))
    }

    fn key(&self) -> Option<String> {
        match self {
            Self::Default => Some(String::new()),
            Self::Named(target) => Some(target.clone()),
            Self::Unknown => None,
        }
    }
}

pub(super) fn built_image_key(target: &DockerTarget, image: &str) -> Option<String> {
    target
        .key()
        .map(|target| format!("{target}\u{0}{}", super::local_image_key(image)))
}

pub(super) struct Reference {
    pub(super) text: String,
    pub(super) offset: usize,
}

pub(super) struct ImageUse {
    pub(super) kind: &'static str,
    pub(super) reference: Reference,
    pub(super) pull_always: bool,
    pub(super) target: DockerTarget,
}

pub(super) enum Fact {
    Use(ImageUse),
    Built {
        tags: Vec<Reference>,
        target: DockerTarget,
        uncertain_output: bool,
    },
    Unknown {
        option: String,
        offset: usize,
    },
}

pub(super) fn facts(command: &Command, script: &str, env: &FxHashMap<String, String>) -> Vec<Fact> {
    if command.prints_arguments() || command.array_literal {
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
                vec![unknown(words, unread.token_index, script)]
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
    let process_env = command_environment(env, command, script);
    let globals = match globals::scan(words, index, script, env, &process_env) {
        Ok(globals) => globals,
        Err(index) => return vec![unknown(words, index, script)],
    };
    let mut index = globals.index;
    let target = globals.target;
    if matches!(
        words.get(index).map(Word::text),
        Some("container" | "image")
    ) {
        index += 1;
    }
    if words.get(index).is_some_and(|word| !word.literal) {
        return vec![unknown(words, index, script)];
    }
    match words.get(index).map(Word::text) {
        Some("run" | "create") => operands::run_fact(words, index + 1, script, env, target),
        Some("pull") => operands::pull_fact(words, index + 1, script, env, target),
        Some("build") => build::docker_build(words, index + 1, script, target, env),
        Some("tag") => build::tag_fact(words, index + 1, script, target),
        Some("buildx") if words.get(index + 1).map(Word::text) == Some("build") => {
            build::buildx_build(words, index + 2, script, target, env)
        }
        _ => Vec::new(),
    }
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

fn unknown(words: &[Word], index: usize, script: &str) -> Fact {
    let word = words.get(index);
    Fact::Unknown {
        option: word.map_or("end of command".to_owned(), |word| {
            word.value.restore_masked_github_expressions(script)
        }),
        offset: word.map_or(0, |word| word.offset),
    }
}
