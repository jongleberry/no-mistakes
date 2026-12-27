//! Variable removals through the shell's `unset` builtin.

use super::binding_updates::{builtin_target_index, shell_identifier, BindingUpdate};
use crate::shell_commands::Command;

/// Read the removals one `unset` command performs. Function-only removals do
/// not change variable expansion; operands after `-v` or no option do.
pub(super) fn read(command: &Command) -> Vec<BindingUpdate> {
    let Some(target) = builtin_target_index(command) else {
        return Vec::new();
    };
    let words = &command.words[target..];
    if !words.first().is_some_and(|word| word.text() == "unset") {
        return Vec::new();
    }
    let mut function_scope = false;
    let mut options = true;
    let mut removed = Vec::new();
    for word in words.iter().skip(1) {
        let text = word.text();
        if options && text == "--" {
            options = false;
            continue;
        }
        if options && text.starts_with('-') && text.len() > 1 {
            for flag in text[1..].chars() {
                match flag {
                    'f' => function_scope = true,
                    'v' => function_scope = false,
                    _ => removed.push(BindingUpdate::Unknown),
                }
            }
            continue;
        }
        if function_scope {
            continue;
        }
        if word.literal && shell_identifier(text) {
            removed.push(BindingUpdate::Named(text.to_owned()));
        } else {
            removed.push(BindingUpdate::Unknown);
        }
    }
    removed
}
