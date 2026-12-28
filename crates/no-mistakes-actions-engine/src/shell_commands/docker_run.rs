//! Option scanning for the image operand of `docker run`.

use super::Word;
use crate::docker_flags::{long_arg, short_kind};

pub struct RunOptions {
    pub image: usize,
    pub pull_always: bool,
    pub entrypoint: Option<String>,
    pub stdin: bool,
    pub help: bool,
}

/// Scan options from `start` and return the image operand plus whether the
/// command always pulls. `scan_word` resolves one word in the caller's
/// environment; `Err` means the word cannot establish the option shape.
pub fn scan_options(
    words: &[Word],
    mut index: usize,
    mut scan_word: impl FnMut(&Word) -> Result<Option<String>, ()>,
) -> Result<RunOptions, usize> {
    let mut scan = RunScan::default();
    while let Some(word) = words.get(index) {
        let scanned = match scan_word(word) {
            Ok(Some(text)) => text,
            Ok(None) if !word.may_split() => word.text().to_owned(),
            Ok(None) | Err(()) => return Err(index),
        };
        let text = scanned.as_str();
        if text == "--" {
            index += 1;
            break;
        }
        if !text.starts_with('-') || text == "-" {
            break;
        }
        index += if text.starts_with("--") {
            scan_long(words, index, word, text, &mut scan_word, &mut scan)?
        } else {
            scan_short(words, index, text, &mut scan_word, &mut scan)?
        };
    }
    Ok(RunOptions {
        image: index,
        pull_always: scan.pull_always,
        entrypoint: scan.entrypoint,
        stdin: scan.stdin,
        help: scan.help,
    })
}

#[derive(Default)]
struct RunScan {
    pull_always: bool,
    entrypoint: Option<String>,
    stdin: bool,
    help: bool,
}

fn scan_long(
    words: &[Word],
    index: usize,
    word: &Word,
    text: &str,
    scan_word: &mut impl FnMut(&Word) -> Result<Option<String>, ()>,
    scan: &mut RunScan,
) -> Result<usize, usize> {
    let (raw, inline) = inline_value(text);
    let name = raw.trim_start_matches('-');
    let Some(takes_value) = long_arg(name) else {
        return Err(index);
    };
    let boolean_false = matches!(inline, Some("0" | "f" | "F" | "FALSE" | "false" | "False"));
    if name == "help" && !boolean_false {
        scan.help = true;
    }
    if name == "interactive" {
        scan.stdin = !boolean_false;
    }
    if matches!(name, "pull" | "entrypoint") {
        let value = option_value(words, index, word, inline, scan_word)?;
        if value.contains("${{") {
            return Err(index);
        }
        if name == "pull" {
            scan.pull_always = value == "always";
        } else {
            let dynamic = if inline.is_some() {
                !word.literal
            } else {
                words.get(index + 1).is_some_and(|word| !word.literal)
            };
            if dynamic {
                return Err(index);
            }
            scan.entrypoint = Some(value);
        }
    }
    let width = option_width(takes_value, inline.is_some()).ok_or(index)?;
    if width == 2 {
        scanned_value(words, index + 1, index, scan_word)?;
    }
    Ok(width)
}

fn scan_short(
    words: &[Word],
    index: usize,
    text: &str,
    scan_word: &mut impl FnMut(&Word) -> Result<Option<String>, ()>,
    scan: &mut RunScan,
) -> Result<usize, usize> {
    let width = short_width(&text[1..], scan).ok_or(index)?;
    if width == 2 {
        scanned_value(words, index + 1, index, scan_word)?;
    }
    Ok(width)
}

fn option_value(
    words: &[Word],
    index: usize,
    word: &Word,
    inline: Option<&str>,
    scan_word: &mut impl FnMut(&Word) -> Result<Option<String>, ()>,
) -> Result<String, usize> {
    if let Some(value) = inline {
        scan_word(word).map_err(|_| index)?.ok_or(index)?;
        return Ok(value.to_owned());
    }
    let value_index = index + 1;
    scan_word(words.get(value_index).ok_or(index)?)
        .map_err(|_| value_index)?
        .ok_or(value_index)
}

fn scanned_value(
    words: &[Word],
    index: usize,
    missing_at: usize,
    scan_word: &mut impl FnMut(&Word) -> Result<Option<String>, ()>,
) -> Result<String, usize> {
    let word = words.get(index).ok_or(missing_at)?;
    match scan_word(word) {
        Ok(Some(value)) => Ok(value),
        Ok(None) if !word.may_split() => Ok(word.text().to_owned()),
        Ok(None) | Err(()) => Err(index),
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

fn short_width(cluster: &str, scan: &mut RunScan) -> Option<usize> {
    let chars: Vec<char> = cluster.chars().collect();
    for (index, &ch) in chars.iter().enumerate() {
        match short_kind(ch)? {
            false => scan.stdin |= ch == 'i',
            true if index + 1 == chars.len() => return Some(2),
            true => return Some(1),
        }
    }
    Some(1)
}
