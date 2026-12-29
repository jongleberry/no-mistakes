//! Tags that a shell command builds in the local Docker store.

use super::{reference, DockerTarget, Fact};
use crate::shell_commands::{MaskedGitHubExpressions, Word};
use rustc_hash::FxHashMap;

mod exporter;
mod names;
mod options;

use exporter::LocalWrite;
use options::{expanded_word, long_width, short_width, ScanState};

pub(super) fn docker_build(
    words: &[Word],
    index: usize,
    script: &MaskedGitHubExpressions<'_>,
    target: DockerTarget,
    env: &FxHashMap<String, String>,
) -> Vec<Fact> {
    build_fact(words, index, script, LocalWrite::Yes, target, env)
}

pub(super) fn buildx_build(
    words: &[Word],
    index: usize,
    script: &MaskedGitHubExpressions<'_>,
    target: DockerTarget,
    env: &FxHashMap<String, String>,
) -> Vec<Fact> {
    build_fact(words, index, script, LocalWrite::Unknown, target, env)
}

fn build_fact(
    words: &[Word],
    mut index: usize,
    script: &MaskedGitHubExpressions<'_>,
    default_write: LocalWrite,
    target: DockerTarget,
    env: &FxHashMap<String, String>,
) -> Vec<Fact> {
    let mut scan = ScanState::default();
    let mut incomplete = false;
    while let Some(word) = words.get(index) {
        let Ok(text) = expanded_word(word, script, env) else {
            incomplete = true;
            break;
        };
        if text == "--" {
            break;
        }
        if !text.starts_with('-') || text == "-" {
            index += 1;
            continue;
        }
        let width = if text.starts_with("--") {
            long_width(&text, words, index, script, env, &mut scan)
        } else {
            short_width(&text, words, index, script, env, &mut scan)
        };
        if width == 0 {
            incomplete = true;
            break;
        }
        index += width;
    }
    if scan.tags.is_empty() || scan.non_building || scan.help {
        return Vec::new();
    }
    let mut local_write = scan.exporters.finish(default_write);
    if incomplete || (scan.method_uncertain && local_write == LocalWrite::Yes) {
        local_write = LocalWrite::Unknown;
    }
    if local_write == LocalWrite::No {
        return Vec::new();
    }
    let uncertain_output = local_write == LocalWrite::Unknown;
    vec![Fact::Built {
        tags: scan.tags,
        target,
        uncertain_output,
    }]
}

pub(super) fn tag_fact(
    words: &[Word],
    start: usize,
    script: &MaskedGitHubExpressions<'_>,
    target: DockerTarget,
    env: &FxHashMap<String, String>,
) -> Vec<Fact> {
    if words.get(start).is_some_and(|word| word.text() == "--help") {
        return Vec::new();
    }
    let Some(word) = words.get(start + 1) else {
        return Vec::new();
    };
    vec![Fact::Built {
        tags: vec![reference(script, word, env)],
        target,
        uncertain_output: false,
    }]
}
