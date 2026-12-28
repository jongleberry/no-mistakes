//! Incremental shell environments for the commands in one run script.

use super::binding_updates::{AssignedNames, BindingUpdate};
use super::judge::{command_backgrounded, TerminationStates};
use super::target_env::{copy_binding, invalidate, AUTO_EXPORT};
use crate::shell_commands::{Assignment, Command, FunctionDefinition, Script};
use rustc_hash::FxHashMap;

mod application;
mod eval;
mod nested;
mod scoped;
use application::{apply_assignment_reachability, before};
use eval::evaluates_as_first_word;
pub(super) use eval::{evaluates_in_caller, sources_file};

/// Visit each command in source order with the environment its shell uses for
/// expansion. `shell` tracks values as the current shell expands them. `child`
/// is the conservative base a nested shell receives: Docker selectors follow export attributes,
/// while other reassigned values remain uncertain. Advancing both in source order avoids replaying assignments or
/// snapshotting the whole environment for commands that never use one.
pub(super) fn analyze(
    base: &FxHashMap<String, String>,
    script: &Script,
    original: &str,
    termination: &TerminationStates,
    visit: &mut dyn FnMut(usize, &FxHashMap<String, String>),
) {
    Analyzer::new(script, original, termination).scope(None, base.clone(), visit);
}

struct Analyzer<'a> {
    assignments: FxHashMap<Option<usize>, Vec<&'a Assignment>>,
    commands: &'a [Command],
    functions: &'a [FunctionDefinition],
    commands_by_scope: FxHashMap<Option<usize>, Vec<usize>>,
    original: &'a str,
    termination: &'a TerminationStates,
}

fn same_shell_scope(commands: &[Command], command: &Command) -> bool {
    command.pipeline.is_none()
        && !command.in_subshell
        && !command.in_command_substitution
        && !command.in_process_substitution
        && !command_backgrounded(commands, command)
}

impl<'a> Analyzer<'a> {
    fn new(script: &'a Script, original: &'a str, termination: &'a TerminationStates) -> Self {
        let Script {
            assignments,
            commands,
            functions,
            ..
        } = script;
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
            functions,
            commands_by_scope,
            original,
            termination,
        }
    }

    fn scope(
        &mut self,
        scope: Option<usize>,
        entry: FxHashMap<String, String>,
        visit: &mut dyn FnMut(usize, &FxHashMap<String, String>),
    ) -> (Vec<String>, FxHashMap<String, String>) {
        let mut shell = entry.clone();
        let mut child = entry;
        let mut assigned = AssignedNames::default();
        let mut locals = scoped::Bindings::default();
        let assignments = self.assignments.get(&scope).cloned().unwrap_or_default();
        let command_indexes = self
            .commands_by_scope
            .get(&scope)
            .cloned()
            .unwrap_or_default();
        let mut assignment_index = 0;
        for &command_index in &command_indexes {
            let command = &self.commands[command_index];
            let before = before(command);
            while let Some(assignment) = assignments.get(assignment_index) {
                if assignment.offset >= before {
                    break;
                }
                locals.enter(assignment, &mut shell, &mut child);
                apply_assignment_reachability(
                    &mut shell,
                    &mut child,
                    &mut assigned,
                    assignment,
                    self.original,
                    self.termination
                        .reachability_before(self.commands, command_index),
                );
                assignment_index += 1;
            }
            locals.expire(before, &mut shell, &mut child);
            visit(command_index, &shell);
            let has_nested_content = self.commands_by_scope.contains_key(&Some(command_index))
                || self.assignments.contains_key(&Some(command_index));
            if has_nested_content {
                let same_shell =
                    evaluates_in_caller(command) && same_shell_scope(self.commands, command);
                let entry = nested::entry(command, &shell, &child, self.original);
                let (names, nested) = self.scope(Some(command_index), entry, visit);
                if same_shell {
                    for name in names {
                        if command.definitely_runs && evaluates_as_first_word(command) {
                            copy_binding(&nested, &mut shell, &name);
                        } else {
                            invalidate(&mut shell, &name);
                        }
                        application::sync_child(&shell, &mut child, &name);
                        assigned.remember(&name);
                    }
                }
            }
            if same_shell_scope(self.commands, command) && command.definitely_runs {
                application::set_export_mode(command, self.functions, &mut shell, &mut assigned);
            }
            let removals = super::unsets::read(command);
            for update in &removals {
                if let BindingUpdate::Named(name) = update {
                    if let Some((_, end)) = command.subshell_scope {
                        locals.save(name, end, &shell, &child);
                    }
                    if command.definitely_runs {
                        super::target_env::mark_shell_local(&mut shell, name);
                    }
                }
            }
            super::binding_updates::apply(removals, &mut shell, &mut child, &mut assigned);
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
            locals.enter(assignment, &mut shell, &mut child);
            apply_assignment_reachability(
                &mut shell,
                &mut child,
                &mut assigned,
                assignment,
                self.original,
                self.termination
                    .trailing(self.commands, &command_indexes, assignment.offset),
            );
            assignment_index += 1;
        }
        locals.expire(usize::MAX, &mut shell, &mut child);
        (assigned.into_names(), shell)
    }
}
