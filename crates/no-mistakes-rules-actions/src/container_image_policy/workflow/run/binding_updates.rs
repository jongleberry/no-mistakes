//! Conservative updates to shell variable bindings.

use super::target_env::invalidate;
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Default)]
pub(super) struct AssignedNames {
    names: Vec<String>,
    seen: FxHashSet<String>,
}

impl AssignedNames {
    pub(super) fn remember(&mut self, name: &str) {
        if !self.seen.contains(name) {
            let name = name.to_owned();
            self.seen.insert(name.clone());
            self.names.push(name);
        }
    }

    pub(super) fn into_names(self) -> Vec<String> {
        self.names
    }
}

pub(super) enum BindingUpdate {
    Named(String),
    Unknown,
}

/// Apply binding removals or writes whose values cannot be proven. An unknown
/// target can name any variable, so every known binding becomes unknown rather
/// than one binding being guessed.
pub(super) fn apply(
    updates: Vec<BindingUpdate>,
    shell: &mut FxHashMap<String, String>,
    child: &mut FxHashMap<String, String>,
    assigned: &mut AssignedNames,
) {
    for update in updates {
        match update {
            BindingUpdate::Named(name) => remove(&name, shell, child, assigned),
            BindingUpdate::Unknown => {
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
    assigned: &mut AssignedNames,
) {
    invalidate(shell, name);
    invalidate(child, name);
    assigned.remember(name);
}

/// The command a same-shell `command` or `builtin` wrapper really invokes.
/// Query forms such as `command -v` execute no command and therefore mutate
/// no binding.
pub(super) fn builtin_target_index(command: &crate::shell_commands::Command) -> Option<usize> {
    let mut index = 0;
    while let Some(word) = command.words.get(index) {
        if !word.literal || !matches!(word.text(), "command" | "builtin") {
            break;
        }
        index += 1;
        while command
            .words
            .get(index)
            .is_some_and(|word| word.text().starts_with('-'))
        {
            if matches!(command.words[index].text(), "-v" | "-V") {
                return None;
            }
            index += 1;
        }
    }
    (index < command.words.len()).then_some(index)
}

pub(super) fn shell_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first == '_' || first.is_ascii_alphabetic())
        && chars.all(|character| character == '_' || character.is_ascii_alphanumeric())
}
