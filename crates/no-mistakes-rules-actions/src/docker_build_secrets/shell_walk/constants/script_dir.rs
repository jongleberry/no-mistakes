mod commands;

use super::super::unquote;
use crate::workflow_script_paths::scripts::resolve_rel_path;
use std::collections::BTreeMap;
use tree_sitter::Node;

pub(super) use commands::cd_target_arg;

#[derive(Clone, Copy, Debug)]
pub(crate) struct ScriptOrigin<'a> {
    pub(crate) path: &'a str,
    pub(crate) allow_dollar_zero: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::docker_build_secrets) enum ResolvedDir {
    Relative(String),
    RepoRoot(String),
}

pub(super) fn eval_dir_expr(
    node: Node<'_>,
    script: &str,
    values: &BTreeMap<&str, ResolvedDir>,
    origin: Option<ScriptOrigin<'_>>,
) -> Option<ResolvedDir> {
    match node.kind() {
        "raw_string" | "word" | "number" => literal_rel(unquote(&script[node.byte_range()])),
        "simple_expansion" | "expansion" => {
            let name = plain_var_name(node, script)?;
            values.get(name).cloned()
        }
        "command_substitution" => commands::eval_cmd_subst(node, script, values, origin),
        "string" => eval_quoted_string(node, script, values, origin),
        // Unquoted `$here/push.sh`.
        "concatenation" => {
            let parts: Vec<_> = node.named_children(&mut node.walk()).collect();
            let [first, second] = parts.as_slice() else {
                return None;
            };
            if second.kind() != "word" || second.start_byte() != first.end_byte() {
                return None;
            }
            let suffix = script[second.byte_range()].strip_prefix('/')?;
            apply_suffix(eval_dir_expr(*first, script, values, origin)?, suffix)
        }
        _ => None,
    }
}

fn eval_quoted_string(
    node: Node<'_>,
    script: &str,
    values: &BTreeMap<&str, ResolvedDir>,
    origin: Option<ScriptOrigin<'_>>,
) -> Option<ResolvedDir> {
    let raw = &script[node.byte_range()];
    if !raw.starts_with('"') || !raw.ends_with('"') {
        return None;
    }
    let mut cursor = node.walk();
    let children: Vec<_> = node.named_children(&mut cursor).collect();
    match children.as_slice() {
        [only]
            if only.start_byte() == node.start_byte() + 1
                && only.end_byte() == node.end_byte() - 1 =>
        {
            if only.kind() == "string_content" {
                literal_rel(&script[only.byte_range()])
            } else {
                eval_dir_expr(*only, script, values, origin)
            }
        }
        [first, second]
            if first.start_byte() == node.start_byte() + 1
                && second.start_byte() == first.end_byte()
                && second.end_byte() == node.end_byte() - 1
                && second.kind() == "string_content" =>
        {
            let suffix = script[second.byte_range()].strip_prefix('/')?;
            let base = eval_dir_expr(*first, script, values, origin)?;
            apply_suffix(base, suffix)
        }
        _ => None,
    }
}

fn plain_var_name<'a>(node: Node<'_>, script: &'a str) -> Option<&'a str> {
    let raw = &script[node.byte_range()];
    let name = match node.kind() {
        "simple_expansion" => raw.strip_prefix('$')?,
        "expansion" => raw.strip_prefix("${")?.strip_suffix('}')?,
        _ => return None,
    };
    let mut chars = name.chars();
    let first = chars.next()?;
    let valid = (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    valid.then_some(name)
}

fn literal_rel(path: &str) -> Option<ResolvedDir> {
    if path.is_empty()
        || path.starts_with('-')
        || path.starts_with('/')
        || path.starts_with('~')
        || !is_safe_path_chars(path)
    {
        return None;
    }
    Some(ResolvedDir::Relative(path.to_owned()))
}

pub(super) fn apply_suffix(base: ResolvedDir, rel_suffix: &str) -> Option<ResolvedDir> {
    if rel_suffix.is_empty() {
        return Some(base);
    }
    if rel_suffix.starts_with('/') || rel_suffix.starts_with('~') || !is_safe_path_chars(rel_suffix)
    {
        return None;
    }
    match base {
        ResolvedDir::Relative(dir) => resolve_rel_path(&dir, rel_suffix).map(ResolvedDir::Relative),
        ResolvedDir::RepoRoot(dir) => resolve_rel_path(&dir, rel_suffix).map(ResolvedDir::RepoRoot),
    }
}

fn is_safe_path_chars(path: &str) -> bool {
    path.chars()
        .all(|c| c.is_alphanumeric() || "._-/ ".contains(c))
}
