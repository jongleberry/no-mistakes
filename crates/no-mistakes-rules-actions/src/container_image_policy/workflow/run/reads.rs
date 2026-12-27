//! Variable writes through the shell's `read`, `mapfile`, and `readarray` builtins.

use super::binding_updates::{builtin_target_index, shell_identifier, BindingUpdate};
use crate::shell_commands::{Command, Word};

/// Read the variables whose values a read builtin replaces. Values are input
/// dependent even when the destination is static, so the destination is
/// invalidated rather than a value being guessed.
pub(super) fn read(command: &Command) -> Vec<BindingUpdate> {
    let Some(target) = builtin_target_index(command) else {
        return Vec::new();
    };
    let words = &command.words[target..];
    let Some(kind) = words.first().and_then(|word| match word.text() {
        "read" => Some(Kind::Read),
        "mapfile" | "readarray" => Some(Kind::Mapfile),
        _ => None,
    }) else {
        return Vec::new();
    };
    let mut options = true;
    let mut positional = Vec::new();
    let mut arrays = Vec::new();
    let mut index = 1;
    while let Some(word) = words.get(index) {
        let text = word.text();
        if options && text == "--" {
            options = false;
        } else if options && text.starts_with('-') && text.len() > 1 {
            if let Some((letter, rest)) = option_argument(kind, text) {
                let inline = (!rest.is_empty()).then_some(rest);
                let argument = if inline.is_none() {
                    index += 1;
                    words.get(index)
                } else {
                    None
                };
                if letter == 'a' && kind == Kind::Read {
                    if let Some(rest) = inline {
                        arrays.push(inline_destination(word, rest));
                    } else if let Some(argument) = argument {
                        arrays.push(destination(argument));
                    }
                }
            }
        } else {
            positional.push(word);
        }
        index += 1;
    }
    destinations(kind, positional, arrays)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Read,
    Mapfile,
}

fn option_argument(kind: Kind, text: &str) -> Option<(char, &str)> {
    let takes = if kind == Kind::Mapfile {
        "dnOsuCc"
    } else {
        "adinNptu"
    };
    let letters = text.strip_prefix('-')?;
    letters
        .char_indices()
        .find(|(_, letter)| takes.contains(*letter))
        .map(|(at, letter)| (letter, &letters[at + letter.len_utf8()..]))
}

fn destinations(
    kind: Kind,
    positional: Vec<&Word>,
    arrays: Vec<BindingUpdate>,
) -> Vec<BindingUpdate> {
    if kind == Kind::Mapfile {
        return match positional.first() {
            Some(word) => vec![destination(word)],
            None => vec![BindingUpdate::Named("MAPFILE".to_owned())],
        };
    }
    if !arrays.is_empty() {
        return arrays;
    }
    if positional.is_empty() {
        return vec![BindingUpdate::Named("REPLY".to_owned())];
    }
    positional.iter().map(|word| destination(word)).collect()
}

fn inline_destination(word: &Word, text: &str) -> BindingUpdate {
    if word.literal && shell_identifier(text) {
        BindingUpdate::Named(text.to_owned())
    } else {
        BindingUpdate::Unknown
    }
}

fn destination(word: &Word) -> BindingUpdate {
    if !word.literal || word.may_split() {
        return BindingUpdate::Unknown;
    }
    let text = word.text();
    if shell_identifier(text) {
        return BindingUpdate::Named(text.to_owned());
    }
    let array = text
        .strip_suffix(']')
        .and_then(|text| text.split_once('['))
        .map(|(name, _)| name)
        .filter(|name| shell_identifier(name));
    array.map_or(BindingUpdate::Unknown, |name| {
        BindingUpdate::Named(name.to_owned())
    })
}
