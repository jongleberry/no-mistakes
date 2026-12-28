//! Reachability-aware application of persistent shell assignments.

use super::super::binding_updates::AssignedNames;
use super::super::env::apply_shell_assignment;
use super::super::judge::Reachability;
use super::super::target_env::invalidate;
use crate::shell_commands::{Assignment, Command, FunctionDefinition};
use rustc_hash::FxHashMap;

pub(super) fn apply_assignment_reachability(
    shell: &mut FxHashMap<String, String>,
    child: &mut FxHashMap<String, String>,
    assigned: &mut AssignedNames,
    assignment: &Assignment,
    original: &str,
    reachability: Reachability,
) {
    match reachability {
        Reachability::Reachable => {
            apply_shell_assignment(shell, assignment, original);
        }
        Reachability::Unknown => {
            invalidate(shell, &assignment.name);
        }
        Reachability::Unreachable => return,
    }
    sync_child(shell, child, &assignment.name);
    assigned.remember(&assignment.name);
}

pub(super) fn before(command: &Command) -> usize {
    command.range.as_ref().map_or_else(
        || command.words.first().map_or(usize::MAX, |word| word.offset),
        |range| range.start,
    )
}

/// `set -a` exports subsequent assignments. Turning it off leaves already
/// exported bindings intact.
pub(super) fn set_export_mode(
    command: &Command,
    functions: &[FunctionDefinition],
    shell: &mut FxHashMap<String, String>,
    assigned: &mut AssignedNames,
) {
    let Some(index) = super::super::binding_updates::builtin_target_index(command) else {
        return;
    };
    if command.words[index].text() != "set"
        || (index == 0
            && functions
                .iter()
                .any(|f| f.name == "set" && f.end <= before(command)))
    {
        return;
    }
    let mut args = command.words[index + 1..].iter();
    while let Some(arg) = args.next() {
        let option = arg.text();
        if !arg.literal || option == "--" || !option.starts_with(['-', '+']) {
            break;
        }
        let named = option.ends_with('o')
            && args
                .next()
                .is_some_and(|word| word.literal && word.text() == "allexport");
        if named || option.contains('a') {
            if option.starts_with('-') {
                shell.insert(super::AUTO_EXPORT.to_owned(), String::new());
            } else {
                shell.remove(super::AUTO_EXPORT);
            }
            assigned.remember(super::AUTO_EXPORT);
        }
    }
}

/// Only Docker selectors use the precise process projection here. Other
/// inherited shell expansions retain their conservative invalidation.
pub(super) fn sync_child(
    shell: &FxHashMap<String, String>,
    child: &mut FxHashMap<String, String>,
    name: &str,
) {
    if super::super::target_env::docker_target_name(name) {
        super::copy_binding(shell, child, name);
    } else {
        invalidate(child, name);
    }
}
