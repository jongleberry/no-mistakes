//! Image operands of `docker run`, `docker create`, and `docker pull`.

use super::{inline_value, option_width, reference, unknown, Fact, ImageUse};
use crate::docker_host_ports::flags::{long_arg, short_kind};
use crate::shell_commands::Word;

pub(super) fn run_fact(words: &[Word], start: usize, script: &str) -> Vec<Fact> {
    let (index, pull_always) = match scan_run_options(words, start) {
        Ok(parsed) => parsed,
        Err(index) => return vec![unknown(words, index)],
    };
    let Some(word) = words.get(index) else {
        return Vec::new();
    };
    vec![Fact::Use(ImageUse {
        kind: "docker run/create",
        reference: reference(script, word),
        pull_always,
    })]
}

fn scan_run_options(words: &[Word], mut index: usize) -> Result<(usize, bool), usize> {
    let mut pull_always = false;
    while let Some(word) = words.get(index) {
        let text = word.text();
        if text == "--" {
            index += 1;
            break;
        }
        if !text.starts_with('-') || text == "-" {
            break;
        }
        if !word.literal {
            return Err(index);
        }
        if text.starts_with("--") {
            let (raw, inline) = inline_value(text);
            let name = raw.trim_start_matches('-');
            let Some(takes_value) = long_arg(name) else {
                return Err(index);
            };
            if name == "pull" {
                let value = inline.or_else(|| words.get(index + 1).map(Word::text));
                pull_always = value == Some("always");
            }
            let width = option_width(takes_value, inline.is_some()).ok_or(index)?;
            if width == 2 && words.get(index + 1).is_none() {
                return Err(index);
            }
            index += width;
        } else {
            let width = short_width(&text[1..]).ok_or(index)?;
            if width == 2 && words.get(index + 1).is_none() {
                return Err(index);
            }
            index += width;
        }
    }
    Ok((index, pull_always))
}

fn short_width(cluster: &str) -> Option<usize> {
    let chars: Vec<char> = cluster.chars().collect();
    for (index, &ch) in chars.iter().enumerate() {
        match short_kind(ch)? {
            false => {}
            true if index + 1 == chars.len() => return Some(2),
            true => return Some(1),
        }
    }
    Some(1)
}

pub(super) fn pull_fact(words: &[Word], start: usize, script: &str) -> Vec<Fact> {
    let index = match scan_pull_options(words, start) {
        Ok(index) => index,
        Err(index) => return vec![unknown(words, index)],
    };
    let Some(word) = words.get(index) else {
        return Vec::new();
    };
    vec![Fact::Use(ImageUse {
        kind: "docker pull",
        reference: reference(script, word),
        pull_always: true,
    })]
}

fn scan_pull_options(words: &[Word], mut index: usize) -> Result<usize, usize> {
    while let Some(word) = words.get(index) {
        let text = word.text();
        if text == "--" {
            index += 1;
            break;
        }
        if !text.starts_with('-') || text == "-" {
            break;
        }
        if !word.literal {
            return Err(index);
        }
        let width = if text.starts_with("--") {
            pull_long_width(text).ok_or(index)?
        } else {
            pull_short_width(text).ok_or(index)?
        };
        if width == 2 && words.get(index + 1).is_none() {
            return Err(index);
        }
        index += width;
    }
    Ok(index)
}

fn pull_long_width(text: &str) -> Option<usize> {
    let (raw, inline) = inline_value(text);
    let name = raw.trim_start_matches('-');
    if matches!(
        name,
        "all-tags" | "quiet" | "disable-content-trust" | "help"
    ) {
        return Some(1);
    }
    if name == "platform" {
        return Some(if inline.is_some() { 1 } else { 2 });
    }
    None
}

fn pull_short_width(text: &str) -> Option<usize> {
    let flags = text.strip_prefix('-').unwrap_or(text);
    flags.chars().all(|ch| matches!(ch, 'a' | 'q')).then_some(1)
}
