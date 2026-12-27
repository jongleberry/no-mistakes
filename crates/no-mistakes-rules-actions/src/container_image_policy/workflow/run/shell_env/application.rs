//! Reachability-aware application of persistent shell assignments.

use super::super::binding_updates::AssignedNames;
use super::super::env::apply_shell_assignment;
use super::super::judge::Reachability;
use super::super::target_env::invalidate;
use crate::shell_commands::{Assignment, Command};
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
    invalidate(child, &assignment.name);
    assigned.remember(&assignment.name);
}

pub(super) fn before(command: &Command) -> usize {
    command.range.as_ref().map_or_else(
        || command.words.first().map_or(usize::MAX, |word| word.offset),
        |range| range.start,
    )
}
