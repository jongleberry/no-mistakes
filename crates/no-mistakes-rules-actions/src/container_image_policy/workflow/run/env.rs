//! Literal environment values visible to one run step.

use super::target_env::{
    insert_value, invalidate, mark_process, mark_shell_local, process_environment,
};
mod expand;
use crate::shell_commands::{Assignment, Command, RunStep};
use crate::yaml_document::Document;
pub(super) use expand::{resolve_shell, valid_name};
use rustc_hash::FxHashMap;

pub(super) fn literal_env(document: &Document, step: &RunStep) -> FxHashMap<String, String> {
    literal_env_parts(document, step.root, step.job_node, step.step_node)
}

pub(super) fn literal_env_parts(
    document: &Document,
    root: usize,
    job_node: Option<usize>,
    step_node: usize,
) -> FxHashMap<String, String> {
    let mut env = literal_env_above_step(document, root, job_node);
    add_env(document, step_node, &mut env);
    env
}

/// Environment whose inherited layers saw earlier `$GITHUB_ENV` writes before
/// the step's own `env:` mapping overlays them.
pub(super) fn literal_env_parts_after_exports(
    document: &Document,
    root: usize,
    job_node: Option<usize>,
    step_node: usize,
    exported: Option<&super::ExportedEnv>,
) -> FxHashMap<String, String> {
    let mut env = literal_env_above_step(document, root, job_node);
    if let Some(exported) = exported {
        exported.invalidate(&mut env);
    }
    add_env(document, step_node, &mut env);
    env
}

fn literal_env_above_step(
    document: &Document,
    root: usize,
    job_node: Option<usize>,
) -> FxHashMap<String, String> {
    let mut env = FxHashMap::default();
    add_env(document, root, &mut env);
    if let Some(job) = job_node {
        add_env(document, job, &mut env);
    }
    env
}

fn add_env(document: &Document, owner: usize, env: &mut FxHashMap<String, String>) {
    let Some(entries) = document
        .field(owner, "env")
        .and_then(|id| document.mapping(id))
    else {
        return;
    };
    for &[key, value] in entries.as_chunks::<2>().0 {
        let Some(name) = document.scalar(key) else {
            continue;
        };
        if let Some(value) = document.scalar_or_primitive(value) {
            if value.contains("${{") {
                invalidate(env, name);
                mark_process(env, name);
            } else {
                insert_value(env, name, value);
            }
        }
    }
}

/// The process environment of one command. Prefix assignments do not affect
/// expansion of that command's own words, but the command itself inherits them.
pub(super) fn command_environment(
    base: &FxHashMap<String, String>,
    command: &Command,
    original: &str,
) -> FxHashMap<String, String> {
    command_environment_expanding(base, base, command, original)
}

/// The environment a command starts, with wrapper operands expanded in a
/// separate caller shell environment.
pub(super) fn command_environment_expanding(
    base: &FxHashMap<String, String>,
    expansion_env: &FxHashMap<String, String>,
    command: &Command,
    original: &str,
) -> FxHashMap<String, String> {
    let mut env = process_environment(base);
    for assignment in &command.environment {
        apply_assignment(&mut env, assignment, original);
    }
    super::wrapper_env::apply(&mut env, expansion_env, command, original);
    env
}

/// Bash preserves the export attribute across ordinary reassignment.
pub(super) fn apply_shell_assignment(
    env: &mut FxHashMap<String, String>,
    assignment: &Assignment,
    original: &str,
) {
    // A conditional attribute-only declaration cannot prove that a later
    // assignment is local. Keep the previous export on the fallthrough path.
    if assignment.attribute_only && !assignment.resolvable && assignment.exported == Some(false) {
        super::target_env::invalidate(env, &assignment.name);
        return;
    }
    let exported = assignment.exported.unwrap_or_else(|| {
        env.contains_key(super::target_env::AUTO_EXPORT)
            || super::target_env::is_exported(env, &assignment.name)
    });
    if !assignment.attribute_only || !assignment.resolvable {
        apply_assignment(env, assignment, original);
    }
    if exported {
        mark_process(env, &assignment.name);
    } else {
        mark_shell_local(env, &assignment.name);
    }
}

pub(super) fn apply_assignment(
    env: &mut FxHashMap<String, String>,
    assignment: &Assignment,
    original: &str,
) {
    let original_value = original.get(assignment.value_span.clone());
    if assignment.resolvable {
        match original_value {
            Some(value) if value.contains("${{") => {
                insert_value(env, &assignment.name, value);
            }
            Some(_) => {
                insert_value(env, &assignment.name, &assignment.value);
            }
            None => {
                invalidate(env, &assignment.name);
            }
        }
    } else {
        invalidate(env, &assignment.name);
    }
}
