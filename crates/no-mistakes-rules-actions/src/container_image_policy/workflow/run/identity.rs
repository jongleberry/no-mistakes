//! Canonical image identity across shell and workflow expressions.

use super::env::{resolve_shell, valid_name};
use crate::docker_build_secrets::secret_expr::expr_close;
use rustc_hash::FxHashMap;

/// Canonical image identity for local-build matching. Simple `env.NAME` and
/// `env['NAME']` expressions resolve in the environment of the step being
/// read. Direct properties of contexts fixed for a job keep their expression
/// text; step outputs and other changing or computed expressions do not form
/// an identity. An unresolvable `env` reference is not an identity.
pub(super) fn expression_identity(
    text: &str,
    env: &FxHashMap<String, String>,
) -> Result<String, ()> {
    if !text.contains("${{") {
        return Ok(text.to_owned());
    }
    let mut out = String::new();
    let mut index = 0;
    while index < text.len() {
        let Some(at) = text[index..].find("${{").map(|at| index + at) else {
            out.push_str(&text[index..]);
            break;
        };
        out.push_str(&text[index..at]);
        let inner_start = at + 3;
        let Some(close) = expr_close(&text[inner_start..]) else {
            return Err(());
        };
        let inner_end = inner_start + close;
        let expression_end = inner_end + 2;
        let inner = text[inner_start..inner_end].trim();
        if let Some(name) = env_name(inner) {
            let value = env.get(name).ok_or(())?;
            if value.contains("${{") || value.contains('`') || value.contains('$') {
                return Err(());
            }
            out.push_str(value);
        } else {
            if inner.contains("env.") || inner.contains("env[") || !stable_job_expression(inner) {
                return Err(());
            }
            out.push_str(&text[at..expression_end]);
        }
        index = expression_end;
    }
    Ok(out)
}

fn env_name(inner: &str) -> Option<&str> {
    if let Some(name) = inner.strip_prefix("env.") {
        return valid_name(name).then_some(name);
    }
    let index = inner.strip_prefix("env[")?.strip_suffix(']')?;
    let name = index
        .strip_prefix('\'')?
        .strip_suffix('\'')
        .or_else(|| index.strip_prefix('"')?.strip_suffix('"'))?;
    valid_name(name).then_some(name)
}

fn stable_job_expression(inner: &str) -> bool {
    let root_end = inner
        .find(['.', '['])
        .filter(|&end| end > 0 && end + 1 < inner.len());
    let Some(mut index) = root_end else {
        return false;
    };
    let root = &inner[..index];
    if !matches!(
        root,
        "github" | "inputs" | "matrix" | "needs" | "runner" | "strategy" | "vars"
    ) {
        return false;
    }
    if root == "github" && step_specific_github_property(inner, index) {
        return false;
    }
    while index < inner.len() {
        match inner.as_bytes()[index] {
            b'.' => {
                index += 1;
                let start = index;
                while inner
                    .as_bytes()
                    .get(index)
                    .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    index += 1;
                }
                if index == start {
                    return false;
                }
            }
            b'[' => {
                let Some(end) = inner[index + 1..].find(']').map(|end| index + 1 + end) else {
                    return false;
                };
                let key = &inner[index + 1..end];
                let quoted = key.len() >= 2
                    && ((key.starts_with('\'') && key.ends_with('\''))
                        || (key.starts_with('"') && key.ends_with('"')));
                if !quoted {
                    return false;
                }
                index = end + 1;
            }
            _ => return false,
        }
    }
    true
}

fn step_specific_github_property(inner: &str, index: usize) -> bool {
    let Some(property) = direct_property(inner, index) else {
        return false;
    };
    matches!(
        property.to_ascii_lowercase().as_str(),
        "action" | "action_path" | "action_ref" | "action_repository" | "action_status"
    )
}

fn direct_property(inner: &str, index: usize) -> Option<String> {
    match inner.as_bytes().get(index)? {
        b'.' => {
            let start = index + 1;
            let mut end = start;
            while inner
                .as_bytes()
                .get(end)
                .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            {
                end += 1;
            }
            (end > start).then(|| inner[start..end].to_owned())
        }
        b'[' => {
            let end = inner[index + 1..].find(']').map(|end| index + 1 + end)?;
            let key = &inner[index + 1..end];
            let key = key
                .strip_prefix('\'')
                .and_then(|key| key.strip_suffix('\''))
                .or_else(|| key.strip_prefix('"').and_then(|key| key.strip_suffix('"')))?;
            Some(key.to_owned())
        }
        _ => None,
    }
}

/// Resolve a Docker operand reference, preferring the argv text captured when
/// shell field splitting was read during command scanning.
pub(super) fn reference_identity(
    reference: &super::docker::Reference,
    shell_env: &FxHashMap<String, String>,
    expression_env: &FxHashMap<String, String>,
) -> Result<String, ()> {
    match reference.identity.as_deref() {
        Some(split) => expression_identity(split, expression_env),
        None => shell_identity(&reference.text, shell_env, expression_env),
    }
}

/// Shell expansion followed by workflow-expression identity canonicalization.
/// The runner evaluates `${{ env.NAME }}` before the script starts, so those
/// expressions use an immutable workflow snapshot while `$NAME` uses shell state.
pub(super) fn shell_identity(
    text: &str,
    shell_env: &FxHashMap<String, String>,
    expression_env: &FxHashMap<String, String>,
) -> Result<String, ()> {
    expression_identity(&resolve_shell(text, shell_env)?, expression_env)
}
