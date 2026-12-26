//! Literal environment values visible to one run step.

use super::target_env::{insert_value, invalidate};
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
    let mut env = FxHashMap::default();
    add_env(document, root, &mut env);
    if let Some(job) = job_node {
        add_env(document, job, &mut env);
    }
    add_env(document, step_node, &mut env);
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

/// Apply earlier assignments in the innermost shell script. A literal
/// assignment known to run replaces the inherited value; any other possible
/// assignment invalidates it. Assignments from outer scripts invalidate the
/// inherited value because whether they are exported cannot be read safely;
/// a separate expansion environment still tracks them because wrapper arguments
/// expand in the calling shell. The prefix assignments of each command that
/// invokes a nested shell are part of that shell's inherited environment before
/// its own assignments run.
pub(super) fn apply_shell_assignments(
    base: &FxHashMap<String, String>,
    assignments: &[Assignment],
    commands: &[Command],
    before: usize,
    scopes: &[Option<usize>],
    original: &str,
) -> FxHashMap<String, String> {
    let mut env = base.clone();
    let mut expansion_env = base.clone();
    for (index, scope) in scopes.iter().enumerate() {
        if let Some(command) = scope.and_then(|index| commands.get(index)) {
            let caller_expansion = expansion_env.clone();
            for assignment in &command.environment {
                apply_assignment(&mut env, assignment, original);
            }
            super::wrapper_env::apply(&mut env, &caller_expansion, command, original);
            expansion_env = env.clone();
        }
        let current = index + 1 == scopes.len();
        for assignment in assignments
            .iter()
            .filter(|assignment| assignment.parent == *scope && assignment.offset < before)
        {
            if !current {
                invalidate(&mut env, &assignment.name);
                apply_assignment(&mut expansion_env, assignment, original);
                continue;
            }
            apply_assignment(&mut env, assignment, original);
            apply_assignment(&mut expansion_env, assignment, original);
        }
    }
    env
}

/// The process environment of one command. Prefix assignments do not affect
/// expansion of that command's own words, but the command itself inherits them.
pub(super) fn command_environment(
    base: &FxHashMap<String, String>,
    command: &Command,
    original: &str,
) -> FxHashMap<String, String> {
    let mut env = base.clone();
    let expansion_env = env.clone();
    for assignment in &command.environment {
        apply_assignment(&mut env, assignment, original);
    }
    super::wrapper_env::apply(&mut env, &expansion_env, command, original);
    env
}

fn apply_assignment(env: &mut FxHashMap<String, String>, assignment: &Assignment, original: &str) {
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

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(is_ident_start) && chars.all(is_ident_part)
}

fn is_ident_start(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphabetic()
}

fn is_ident_part(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphanumeric()
}
