//! Variable removals through the shell's `unset` builtin.

use super::shell_env::remember;
use super::target_env::invalidate;
use crate::shell_commands::Command;
use rustc_hash::FxHashMap;

enum Removal {
    Named(String),
    Unknown,
}

/// Apply the removals one command performs after the command itself runs. An
/// operand that is not a static shell identifier can name any variable, so
/// every known binding becomes unknown rather than one binding being guessed.
pub(super) fn apply(
    command: &Command,
    shell: &mut FxHashMap<String, String>,
    child: &mut FxHashMap<String, String>,
    assigned: &mut Vec<String>,
) {
    for removal in removals(command) {
        match removal {
            Removal::Named(name) => remove(&name, shell, child, assigned),
            Removal::Unknown => {
                let mut names = shell
                    .keys()
                    .chain(child.keys())
                    .filter(|name| !name.starts_with('\0'))
                    .cloned()
                    .collect::<Vec<_>>();
                names.sort();
                names.dedup();
                for name in names {
                    remove(&name, shell, child, assigned);
                }
            }
        }
    }
}

fn remove(
    name: &str,
    shell: &mut FxHashMap<String, String>,
    child: &mut FxHashMap<String, String>,
    assigned: &mut Vec<String>,
) {
    invalidate(shell, name);
    invalidate(child, name);
    remember(assigned, name);
}

fn removals(command: &Command) -> Vec<Removal> {
    if !command
        .words
        .first()
        .is_some_and(|word| word.base_name() == "unset")
    {
        return Vec::new();
    }
    let mut function_scope = false;
    let mut options = true;
    let mut removed = Vec::new();
    for word in command.words.iter().skip(1) {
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
                    _ => removed.push(Removal::Unknown),
                }
            }
            continue;
        }
        if function_scope {
            continue;
        }
        if word.literal && shell_identifier(text) {
            removed.push(Removal::Named(text.to_owned()));
        } else {
            removed.push(Removal::Unknown);
        }
    }
    removed
}

fn shell_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first == '_' || first.is_ascii_alphabetic())
        && chars.all(|character| character == '_' || character.is_ascii_alphanumeric())
}
