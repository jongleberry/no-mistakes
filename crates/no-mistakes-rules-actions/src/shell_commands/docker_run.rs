//! Option scanning for the image operand of `docker run`.

use super::Word;
use crate::docker_host_ports::flags::{long_arg, short_kind};

pub(crate) struct RunOptions {
    pub(crate) image: usize,
    pub(crate) pull_always: bool,
    pub(crate) entrypoint: Option<String>,
    pub(crate) help: bool,
}

/// Scan options from `start` and return the image operand plus whether the
/// command always pulls. `scan_word` resolves one word in the caller's
/// environment; `Err` means the word cannot establish the option shape.
pub(crate) fn scan_options(
    words: &[Word],
    mut index: usize,
    mut scan_word: impl FnMut(&Word) -> Result<Option<String>, ()>,
) -> Result<RunOptions, usize> {
    let mut pull_always = false;
    let mut entrypoint = None;
    let mut help = false;
    while let Some(word) = words.get(index) {
        let Some(scanned) = scan_word(word).map_err(|_| index)? else {
            break;
        };
        let text = scanned.as_str();
        if text == "--" {
            index += 1;
            break;
        }
        if !text.starts_with('-') || text == "-" {
            break;
        }
        if text.starts_with("--") {
            let (raw, inline) = inline_value(text);
            let name = raw.trim_start_matches('-');
            let Some(takes_value) = long_arg(name) else {
                return Err(index);
            };
            if name == "help"
                && !matches!(inline, Some("0" | "f" | "F" | "FALSE" | "false" | "False"))
            {
                help = true;
            }
            if matches!(name, "pull" | "entrypoint") {
                let value = if let Some(value) = inline {
                    value.to_owned()
                } else {
                    let value_word = words.get(index + 1).ok_or(index)?;
                    scan_word(value_word)
                        .map_err(|_| index + 1)?
                        .ok_or(index + 1)?
                };
                if value.contains("${{") {
                    return Err(index);
                }
                if name == "pull" {
                    pull_always = value == "always";
                } else {
                    let dynamic = if inline.is_some() {
                        !word.literal
                    } else {
                        words.get(index + 1).is_some_and(|word| !word.literal)
                    };
                    if dynamic {
                        return Err(index);
                    }
                    entrypoint = Some(value);
                }
            }
            let width = option_width(takes_value, inline.is_some()).ok_or(index)?;
            if width == 2 {
                let value_word = words.get(index + 1).ok_or(index)?;
                if scan_word(value_word).map_err(|_| index + 1)?.is_none() {
                    return Err(index + 1);
                }
            }
            index += width;
        } else {
            let width = short_width(&text[1..]).ok_or(index)?;
            if width == 2 {
                let value_word = words.get(index + 1).ok_or(index)?;
                if scan_word(value_word).map_err(|_| index + 1)?.is_none() {
                    return Err(index + 1);
                }
            }
            index += width;
        }
    }
    Ok(RunOptions {
        image: index,
        pull_always,
        entrypoint,
        help,
    })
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
