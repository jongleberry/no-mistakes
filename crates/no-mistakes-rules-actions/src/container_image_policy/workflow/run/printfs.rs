//! Variable writes through the shell's `printf -v` form.

use super::binding_updates::{builtin_target_index, shell_identifier, BindingUpdate};
use crate::shell_commands::Command;

/// Read the variable `printf -v` replaces. Its output is format-dependent, so
/// a statically named destination is invalidated rather than assigned a value.
pub(super) fn read(command: &Command) -> Vec<BindingUpdate> {
    let Some(target) = builtin_target_index(command) else {
        return Vec::new();
    };
    let words = &command.words[target..];
    if !words.first().is_some_and(|word| word.text() == "printf") {
        return Vec::new();
    }
    let mut index = 1;
    while let Some(word) = words.get(index) {
        let text = word.text();
        if text == "--" || !text.starts_with('-') || text == "-" {
            break;
        }
        if let Some(inline) = text.strip_prefix("-v") {
            if !inline.is_empty() {
                return vec![destination(word, inline)];
            }
            return match words.get(index + 1) {
                Some(word) => vec![destination(word, word.text())],
                None => Vec::new(),
            };
        }
        index += 1;
    }
    Vec::new()
}

fn destination(word: &crate::shell_commands::Word, text: &str) -> BindingUpdate {
    if word.literal && !word.may_split() && shell_identifier(text) {
        BindingUpdate::Named(text.to_owned())
    } else {
        BindingUpdate::Unknown
    }
}
