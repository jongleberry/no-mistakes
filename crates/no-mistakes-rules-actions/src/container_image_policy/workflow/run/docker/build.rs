//! Tags that a shell command builds in the local Docker store.

use super::{reference, DockerTarget, Fact};
use crate::shell_commands::Word;
use rustc_hash::FxHashMap;

mod exporter;
mod options;

use exporter::{Exporters, LocalWrite};
use options::{expanded_word, long_width, short_width};

pub(super) fn docker_build(
    words: &[Word],
    index: usize,
    script: &str,
    target: DockerTarget,
    env: &FxHashMap<String, String>,
) -> Vec<Fact> {
    build_fact(words, index, script, LocalWrite::Yes, target, env)
}

pub(super) fn buildx_build(
    words: &[Word],
    index: usize,
    script: &str,
    target: DockerTarget,
    env: &FxHashMap<String, String>,
) -> Vec<Fact> {
    build_fact(words, index, script, LocalWrite::Unknown, target, env)
}

fn build_fact(
    words: &[Word],
    mut index: usize,
    script: &str,
    default_write: LocalWrite,
    target: DockerTarget,
    env: &FxHashMap<String, String>,
) -> Vec<Fact> {
    let mut exporters = Exporters::default();
    let mut tags = Vec::new();
    while let Some(word) = words.get(index) {
        let text = expanded_word(word, script, env);
        if !text.starts_with('-') || text == "-" {
            index += 1;
            continue;
        }
        let width = if text.starts_with("--") {
            long_width(&text, words, index, script, env, &mut exporters, &mut tags)
        } else {
            short_width(&text, words, index, script, env, &mut exporters, &mut tags)
        };
        if width == 0 {
            break;
        }
        index += width;
    }
    if tags.is_empty() {
        return Vec::new();
    }
    let local_write = exporters.finish(default_write);
    if local_write == LocalWrite::No {
        return Vec::new();
    }
    let uncertain_output = local_write == LocalWrite::Unknown;
    vec![Fact::Built {
        tags,
        target,
        uncertain_output,
    }]
}

pub(super) fn tag_fact(
    words: &[Word],
    start: usize,
    script: &str,
    target: DockerTarget,
) -> Vec<Fact> {
    let index = start + usize::from(words.get(start).map(Word::text) == Some("--help"));
    let Some(word) = words.get(index + 1) else {
        return Vec::new();
    };
    vec![Fact::Built {
        tags: vec![reference(script, word)],
        target,
        uncertain_output: false,
    }]
}
