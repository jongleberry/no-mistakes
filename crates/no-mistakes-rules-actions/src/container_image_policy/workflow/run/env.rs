//! Literal environment values visible to one run step.

use crate::docker_build_secrets::secret_expr::expr_close;
use crate::shell_commands::{Assignment, RunStep};
use crate::yaml_document::Document;
use rustc_hash::FxHashMap;

pub(super) fn literal_env(document: &Document, step: &RunStep) -> FxHashMap<String, String> {
    let mut env = FxHashMap::default();
    add_env(document, step.root, &mut env);
    if let Some(job) = step.job_node {
        add_env(document, job, &mut env);
    }
    add_env(document, step.step_node, &mut env);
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
                env.remove(name);
            } else {
                env.insert(name.to_owned(), value.to_owned());
            }
        }
    }
}

/// Apply earlier assignments in the innermost shell script. A literal
/// assignment known to run replaces the inherited value; any other possible
/// assignment invalidates it. Assignments from outer scripts invalidate the
/// inherited value because whether they are exported cannot be read safely.
pub(super) fn apply_shell_assignments(
    base: &FxHashMap<String, String>,
    assignments: &[Assignment],
    before: usize,
    scopes: &[Option<usize>],
    original: &str,
) -> FxHashMap<String, String> {
    let mut env = base.clone();
    for (index, scope) in scopes.iter().enumerate() {
        let current = index + 1 == scopes.len();
        for assignment in assignments
            .iter()
            .filter(|assignment| assignment.parent == *scope && assignment.offset < before)
        {
            if !current {
                env.remove(&assignment.name);
                continue;
            }
            let original_value = original.get(assignment.value_span.clone());
            if assignment.resolvable {
                match original_value {
                    Some(value) if value.contains("${{") => {
                        env.insert(assignment.name.clone(), value.to_owned());
                    }
                    Some(_) => {
                        env.insert(assignment.name.clone(), assignment.value.clone());
                    }
                    None => {
                        env.remove(&assignment.name);
                    }
                }
            } else {
                env.remove(&assignment.name);
            }
        }
    }
    env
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
