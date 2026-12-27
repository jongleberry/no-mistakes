//! Literal environment values visible to one run step.

use super::target_env::{
    insert_value, invalidate, mark_process, mark_shell_local, process_environment,
};
use crate::docker_build_secrets::secret_expr::expr_close;
use crate::shell_commands::{Assignment, Command, RunStep};
use crate::yaml_document::Document;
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

/// Apply a persistent shell assignment. Ordinary assignments are expansion
/// bindings only; `export` makes the value part of later process environments.
pub(super) fn apply_shell_assignment(
    env: &mut FxHashMap<String, String>,
    assignment: &Assignment,
    original: &str,
) {
    apply_assignment(env, assignment, original);
    if assignment.exported {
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

/// Replace simple `$NAME` and `${NAME}` shell variables. Every other dynamic
/// form, including an unset variable, makes the reference unreadable.
pub(super) fn resolve_shell(text: &str, env: &FxHashMap<String, String>) -> Result<String, ()> {
    if !text.contains('$') {
        return Ok(text.to_owned());
    }
    let bytes = text.as_bytes();
    let mut out = String::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != b'$' {
            let next = text[index..]
                .find('$')
                .map(|at| index + at)
                .unwrap_or(bytes.len());
            out.push_str(&text[index..next]);
            index = next;
            continue;
        }
        if text[index..].starts_with("${{") {
            let Some(close) = expr_close(&text[index + 3..]) else {
                return Err(());
            };
            let end = index + 3 + close + 2;
            out.push_str(&text[index..end]);
            index = end;
            continue;
        }
        let (name, end) = shell_variable(text, index).ok_or(())?;
        let Some(value) = env.get(name) else {
            return Err(());
        };
        if value.contains('`') || (value.contains('$') && !value.contains("${{")) {
            return Err(());
        }
        out.push_str(value);
        index = end;
    }
    Ok(out)
}

fn shell_variable(text: &str, dollar: usize) -> Option<(&str, usize)> {
    let rest = &text[dollar + 1..];
    if let Some(inner) = rest.strip_prefix('{') {
        let close = inner.find('}')?;
        let name = &inner[..close];
        return valid_name(name).then_some((name, dollar + close + 3));
    }
    let len = rest
        .char_indices()
        .take_while(|(index, ch)| {
            (*index == 0 && is_ident_start(*ch)) || (*index > 0 && is_ident_part(*ch))
        })
        .map(|(index, ch)| index + ch.len_utf8())
        .last()?;
    let name = &rest[..len];
    valid_name(name).then_some((name, dollar + 1 + len))
}

pub(super) fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(is_ident_start) && chars.all(is_ident_part)
}

fn is_ident_start(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphabetic()
}

fn is_ident_part(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphanumeric()
}
