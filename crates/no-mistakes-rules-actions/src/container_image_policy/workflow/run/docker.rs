//! Docker image references in one shell command.

use super::super::super::policy::canonicalize_image;
use crate::shell_commands::{Command, Word};
use rustc_hash::FxHashMap;

/// Docker uses `latest` when a reference has no tag, so local-image identity
/// normalizes that spelling in addition to the registry and namespace.
pub(super) fn local_image_key(image: &str) -> String {
    let canonical = canonicalize_image(image);
    if canonical.contains('@') {
        return canonical;
    }
    let name = canonical.rsplit('/').next().unwrap_or(&canonical);
    if name.contains(':') {
        canonical
    } else {
        format!("{canonical}:latest")
    }
}

mod build;
mod fact;
mod globals;
mod invocation;
mod operands;
mod remove;
mod target;

pub(super) use fact::{Fact, ImageUse, Reference};
pub(super) use invocation::context_use;
use invocation::Invocation;
pub(super) use target::DockerTarget;

pub(super) fn target_from_environment(env: &FxHashMap<String, String>) -> DockerTarget {
    globals::target_from_environment(env)
}

pub(super) fn built_image_key(target: &DockerTarget, image: &str) -> Option<String> {
    target
        .key()
        .map(|target| format!("{target}\u{0}{}", local_image_key(image)))
}

pub(super) fn facts(
    command: &Command,
    script: &str,
    env: &FxHashMap<String, String>,
    function_shadowed: bool,
) -> Vec<Fact> {
    let words = &command.words;
    let (mut index, target, docker_index) = match invocation::parse(command, script, env) {
        Invocation::None => return Vec::new(),
        Invocation::Unknown(index) => return vec![unknown(words, index, script)],
        Invocation::Docker {
            index,
            docker_index,
            target,
        } => (index, target, docker_index),
    };
    if function_shadowed && !bypasses_function(words, docker_index) {
        return vec![Fact::Shadowed {
            offset: words.get(docker_index).map_or(0, |word| word.offset),
        }];
    }
    let keyword = words.get(index).map(Word::text);
    let image_keyword = keyword == Some("image");
    if matches!(keyword, Some("container" | "image")) {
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
        Some("rm" | "rmi" | "remove") if image_keyword => {
            remove::remove_fact(words, index + 1, script, target, env)
        }
        Some("prune") if image_keyword => remove::prune_fact(words, index + 1, script, target, env),
        Some("system") if words.get(index + 1).map(Word::text) == Some("prune") => {
            remove::prune_fact(words, index + 2, script, target, env)
        }
        Some("rmi") => remove::remove_fact(words, index + 1, script, target, env),
        Some("buildx") if words.get(index + 1).map(Word::text) == Some("build") => {
            build::buildx_build(words, index + 2, script, target, env)
        }
        _ => Vec::new(),
    }
}

fn bypasses_function(words: &[Word], docker_index: usize) -> bool {
    words
        .first()
        .is_some_and(|word| word.literal && word.base_name() == "command")
        || words
            .get(docker_index)
            .is_some_and(|word| word.text().contains('/'))
}

/// Mark a fact's daemon unknown when it depends on the mutable default context.
pub(super) fn fact_with_unknown_default_context(fact: Fact) -> Fact {
    fn unknown(target: &mut DockerTarget) {
        if target.uses_default_context() {
            target.unknown("--context");
        }
    }
    match fact {
        Fact::Use(mut image) => {
            unknown(&mut image.target);
            Fact::Use(image)
        }
        Fact::Built {
            tags,
            mut target,
            uncertain_output,
        } => {
            unknown(&mut target);
            Fact::Built {
                tags,
                target,
                uncertain_output,
            }
        }
        Fact::Removed {
            references,
            mut target,
            unreadable,
        } => {
            unknown(&mut target);
            Fact::Removed {
                references,
                target,
                unreadable,
            }
        }
        Fact::Pruned { mut target } => {
            unknown(&mut target);
            Fact::Pruned { target }
        }
        unknown_fact => unknown_fact,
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

fn unknown(words: &[Word], index: usize, script: &str) -> Fact {
    let word = words.get(index);
    Fact::Unknown {
        option: word.map_or("end of command".to_owned(), |word| {
            word.value.restore_masked_github_expressions(script)
        }),
        offset: word.map_or(0, |word| word.offset),
    }
}
