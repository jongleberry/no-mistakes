//! Canonical image identity across shell and workflow expressions.

use super::env::{resolve_shell, valid_name};
use crate::docker_build_secrets::secret_expr::expr_close;
use rustc_hash::FxHashMap;

/// Canonical image identity for local-build matching. Simple `env.NAME`
/// expressions resolve in the environment of the step being read, while
/// expressions without `env.` keep their text because job and workflow
/// contexts do not change between steps of that job. An unresolvable `env`
/// reference is not an identity.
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
        if let Some(name) = inner.strip_prefix("env.") {
            if !valid_name(name) {
                return Err(());
            }
            let value = env.get(name).ok_or(())?;
            if value.contains("${{") || value.contains('`') || value.contains('$') {
                return Err(());
            }
            out.push_str(value);
        } else {
            if inner.contains("env.") {
                return Err(());
            }
            out.push_str(&text[at..expression_end]);
        }
        index = expression_end;
    }
    Ok(out)
}

/// Shell expansion followed by workflow-expression identity canonicalization.
pub(super) fn shell_identity(text: &str, env: &FxHashMap<String, String>) -> Result<String, ()> {
    expression_identity(&resolve_shell(text, env)?, env)
}
