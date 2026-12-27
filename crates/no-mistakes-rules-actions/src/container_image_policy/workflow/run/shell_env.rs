//! Incremental shell environments for the commands in one run script.

use super::binding_updates::{AssignedNames, BindingUpdate};
use super::env::{apply_assignment, apply_shell_assignment, command_environment_expanding};
use super::target_env::{insert_value, invalidate};
use crate::shell_commands::{executable, Assignment, Command};
use rustc_hash::FxHashMap;

mod eval;
pub(super) use eval::evaluates_in_caller;
use eval::{evaluates_as_first_word, sources_file};

/// Visit each command in source order with the environment its shell uses for
/// expansion. `shell` tracks values as the current shell expands them. `child`
/// is the conservative base a nested shell receives: assignments in an outer
/// shell invalidate inherited values because their exported state cannot be
/// read safely. Advancing both in source order avoids replaying assignments or
/// snapshotting the whole environment for commands that never use one.
pub(super) fn analyze(
    base: &FxHashMap<String, String>,
    assignments: &[Assignment],
    commands: &[Command],
    original: &str,
    visit: &mut dyn FnMut(usize, &FxHashMap<String, String>),
) {
    Analyzer::new(assignments, commands, original).scope(None, base.clone(), visit);
}

struct Analyzer<'a> {
    assignments: FxHashMap<Option<usize>, Vec<&'a Assignment>>,
    commands: &'a [Command],
    commands_by_scope: FxHashMap<Option<usize>, Vec<usize>>,
    original: &'a str,
}

impl<'a> Analyzer<'a> {
    fn new(assignments: &'a [Assignment], commands: &'a [Command], original: &'a str) -> Self {
        let mut grouped_assignments: FxHashMap<Option<usize>, Vec<&Assignment>> =
            FxHashMap::default();
        for assignment in assignments {
            grouped_assignments
                .entry(assignment.parent)
                .or_default()
                .push(assignment);
        }
        let mut commands_by_scope: FxHashMap<Option<usize>, Vec<usize>> = FxHashMap::default();
        for (index, command) in commands.iter().enumerate() {
            commands_by_scope
                .entry(command.parent)
                .or_default()
                .push(index);
        }
        for indexes in commands_by_scope.values_mut() {
            indexes.sort_by_key(|&index| before(&commands[index]));
        }
        Self {
            assignments: grouped_assignments,
            commands,
            commands_by_scope,
            original,
        }
    }

    fn scope(
        &mut self,
        scope: Option<usize>,
        entry: FxHashMap<String, String>,
        visit: &mut dyn FnMut(usize, &FxHashMap<String, String>),
    ) -> Vec<(String, Option<String>)> {
        let mut shell = entry.clone();
        let mut child = entry;
        let mut assigned = AssignedNames::default();
        let assignments = self.assignments.get(&scope).cloned().unwrap_or_default();
        let command_indexes = self
            .commands_by_scope
            .get(&scope)
            .cloned()
            .unwrap_or_default();
        let mut assignment_index = 0;
        for command_index in command_indexes {
            let command = &self.commands[command_index];
            let before = before(command);
            while let Some(assignment) = assignments.get(assignment_index) {
                if assignment.offset >= before {
                    break;
                }
                apply_shell_assignment(&mut shell, assignment, self.original);
                invalidate(&mut child, &assignment.name);
                assigned.remember(&assignment.name);
                assignment_index += 1;
            }
            visit(command_index, &shell);
            let has_nested_content = self.commands_by_scope.contains_key(&Some(command_index))
                || self.assignments.contains_key(&Some(command_index));
            if has_nested_content {
                let same_shell = evaluates_in_caller(command);
                let entry = if same_shell {
                    let mut entry = shell.clone();
                    for assignment in &command.environment {
                        apply_assignment(&mut entry, assignment, self.original);
                    }
                    entry
                } else if starts_ssh(command) {
                    FxHashMap::default()
                } else if let Some(mut container) =
                    super::container_env::environment(command, &shell, self.original)
                {
                    super::wrapper_env::apply_container(
                        &mut container,
                        &shell,
                        command,
                        self.original,
                    );
                    container
                } else {
                    command_environment_expanding(&child, &shell, command, self.original)
                };
                let nested = self.scope(Some(command_index), entry, visit);
                if same_shell {
                    for (name, value) in nested {
                        if command.definitely_runs && evaluates_as_first_word(command) {
                            if let Some(value) = value {
                                insert_value(&mut shell, &name, &value);
                            } else {
                                invalidate(&mut shell, &name);
                            }
                            super::target_env::mark_shell_local(&mut shell, &name);
                        } else {
                            invalidate(&mut shell, &name);
                        }
                        invalidate(&mut child, &name);
                        assigned.remember(&name);
                    }
                }
            }
            super::binding_updates::apply(
                super::unsets::read(command),
                &mut shell,
                &mut child,
                &mut assigned,
            );
            super::binding_updates::apply(
                super::reads::read(command),
                &mut shell,
                &mut child,
                &mut assigned,
            );
            super::binding_updates::apply(
                super::printfs::read(command),
                &mut shell,
                &mut child,
                &mut assigned,
            );
            if sources_file(command) && !has_nested_content {
                super::binding_updates::apply(
                    vec![BindingUpdate::Unknown],
                    &mut shell,
                    &mut child,
                    &mut assigned,
                );
            }
        }
        while let Some(assignment) = assignments.get(assignment_index) {
            apply_shell_assignment(&mut shell, assignment, self.original);
            invalidate(&mut child, &assignment.name);
            assigned.remember(&assignment.name);
            assignment_index += 1;
        }
        assigned
            .into_names()
            .into_iter()
            .map(|name| {
                let value = shell.get(&name).cloned();
                (name, value)
            })
            .collect()
    }
}

fn starts_ssh(command: &Command) -> bool {
    executable(&command.words, 0)
        .and_then(|index| command.words.get(index))
        .is_some_and(|word| word.base_name() == "ssh")
}

fn before(command: &Command) -> usize {
    command.range.as_ref().map_or_else(
        || command.words.first().map_or(usize::MAX, |word| word.offset),
        |range| range.start,
    )
}
