//! Tags that a shell command builds in the job's local Docker store.

use super::{inline_value, reference, DockerTarget, Fact, Reference};
use crate::shell_commands::Word;

pub(super) fn build_fact(
    words: &[Word],
    mut index: usize,
    script: &str,
    default_load: bool,
    target: DockerTarget,
) -> Vec<Fact> {
    let mut load = default_load;
    let mut tags = Vec::new();
    while let Some(word) = words.get(index) {
        let text = word.text();
        if !text.starts_with('-') || text == "-" {
            index += 1;
            continue;
        }
        if !word.literal {
            break;
        }
        let width = if text.starts_with("--") {
            long_width(text, words, index, script, &mut load, &mut tags)
        } else {
            short_width(text, words, index, script, &mut tags)
        };
        if width == 0 {
            break;
        }
        index += width;
    }
    (load && !tags.is_empty())
        .then_some(Fact::Built { tags, target })
        .into_iter()
        .collect()
}

fn long_width(
    text: &str,
    words: &[Word],
    index: usize,
    script: &str,
    load: &mut bool,
    tags: &mut Vec<Reference>,
) -> usize {
    let (raw, inline) = inline_value(text);
    let name = raw.trim_start_matches('-');
    if name == "load" {
        *load = inline != Some("false");
        return 1;
    }
    if matches!(name, "tag") {
        if let Some(value) = inline {
            tags.push(Reference {
                text: value.to_owned(),
                offset: words[index].offset,
            });
        } else if let Some(word) = words.get(index + 1) {
            tags.push(reference(script, word));
        }
    }
    if inline.is_some() || build_bool(name) {
        1
    } else if build_value(name) {
        2
    } else {
        0
    }
}

fn short_width(
    text: &str,
    words: &[Word],
    index: usize,
    script: &str,
    tags: &mut Vec<Reference>,
) -> usize {
    let cluster = text.strip_prefix('-').unwrap_or(text);
    let chars: Vec<char> = cluster.chars().collect();
    for (position, &ch) in chars.iter().enumerate() {
        if ch == 'q' {
            continue;
        }
        if !matches!(ch, 'f' | 'o' | 't') {
            return 0;
        }
        let inline: String = chars[position + 1..].iter().collect();
        if ch == 't' {
            if inline.is_empty() {
                if let Some(word) = words.get(index + 1) {
                    tags.push(reference(script, word));
                }
            } else {
                tags.push(Reference {
                    text: inline.trim_start_matches('=').to_owned(),
                    offset: words[index].offset,
                });
            }
        }
        return if inline.is_empty() { 2 } else { 1 };
    }
    1
}

fn build_bool(name: &str) -> bool {
    matches!(
        name,
        "check"
            | "disable-content-trust"
            | "force-rm"
            | "help"
            | "no-cache"
            | "no-hints"
            | "provenance"
            | "pull"
            | "push"
            | "quiet"
            | "rm"
            | "sbom"
            | "squash"
    )
}

fn build_value(name: &str) -> bool {
    matches!(
        name,
        "add-host"
            | "allow"
            | "annotation"
            | "attest"
            | "build-arg"
            | "build-context"
            | "cache-from"
            | "cache-to"
            | "cgroup-parent"
            | "cpu-period"
            | "cpu-quota"
            | "cpu-shares"
            | "cpuset-cpus"
            | "cpuset-mems"
            | "file"
            | "iidfile"
            | "label"
            | "memory"
            | "memory-swap"
            | "metadata-file"
            | "network"
            | "output"
            | "platform"
            | "secret"
            | "shm-size"
            | "ssh"
            | "tag"
            | "target"
            | "ulimit"
    )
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
    }]
}
