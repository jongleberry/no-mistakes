use super::patterns::{compile_file_set, is_literal, FileSet, TaskGlob, Tool};
use super::unanalyzable_warning;
use crate::tests::Warning;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NxScope {
    Project,
    Workspace,
}

pub(super) struct NxProject<'a> {
    pub(super) name: Option<&'a str>,
    pub(super) root: &'a str,
}

/// Nx hashes `{projectRoot}` and `{workspaceRoot}` filesets apart, so an exclusion in one
/// cannot remove a file the other selects.
pub(super) fn compile_scopes(
    expanded: Vec<(NxScope, TaskGlob)>,
    project_root: &str,
    file: &str,
    warnings: &mut Vec<Warning>,
) -> Vec<FileSet> {
    let (project, workspace): (Vec<_>, Vec<_>) = expanded
        .into_iter()
        .partition(|(scope, _)| *scope == NxScope::Project);
    [(project, project_root), (workspace, "")]
        .into_iter()
        .filter(|(group, _)| !group.is_empty())
        .map(|(group, base)| {
            let mut globs: Vec<TaskGlob> = group.into_iter().map(|(_, glob)| glob).collect();
            // A group of exclusions alone selects every other file in its scope.
            if globs.iter().all(|glob| glob.negated) {
                globs.push(TaskGlob::new(false, base, "**"));
            }
            compile_file_set(Tool::Nx, &globs, file, warnings)
        })
        .collect()
}

pub(super) fn expand_nx_list(
    items: &[Value],
    named_inputs: &BTreeMap<String, Vec<Value>>,
    project: &NxProject<'_>,
    file: &str,
    visited: &mut BTreeSet<String>,
    out: &mut Vec<(NxScope, TaskGlob)>,
    warnings: &mut Vec<Warning>,
) {
    for item in items {
        match item {
            Value::String(text) => {
                expand_nx_string(text, named_inputs, project, file, visited, out, warnings);
            }
            Value::Object(map) => expand_nx_object(map, project, file, out, warnings),
            _ => warnings.push(unanalyzable_warning(
                file,
                format!("unsupported Nx input entry `{item}` in `{file}`"),
            )),
        }
    }
}

fn expand_nx_string(
    raw: &str,
    named_inputs: &BTreeMap<String, Vec<Value>>,
    project: &NxProject<'_>,
    file: &str,
    visited: &mut BTreeSet<String>,
    out: &mut Vec<(NxScope, TaskGlob)>,
    warnings: &mut Vec<Warning>,
) {
    let trimmed = raw.trim();
    if trimmed.starts_with('^') {
        warnings.push(unanalyzable_warning(
            file,
            format!("unsupported cross-project Nx input `{trimmed}` in `{file}`"),
        ));
        return;
    }
    if let Some(entries) = named_inputs.get(trimmed) {
        if !visited.insert(trimmed.to_string()) {
            warnings.push(unanalyzable_warning(
                file,
                format!("cyclic Nx namedInput `{trimmed}` in `{file}`"),
            ));
            return;
        }
        expand_nx_list(entries, named_inputs, project, file, visited, out, warnings);
        visited.remove(trimmed);
        return;
    }
    out.push(expand_nx_fileset(trimmed, project, file, warnings));
}

fn expand_nx_object(
    map: &Map<String, Value>,
    project: &NxProject<'_>,
    file: &str,
    out: &mut Vec<(NxScope, TaskGlob)>,
    warnings: &mut Vec<Warning>,
) {
    if map.len() == 1 {
        if let Some(fileset) = map.get("fileset").and_then(Value::as_str) {
            out.push(expand_nx_fileset(fileset.trim(), project, file, warnings));
            return;
        }
    }
    let keys: Vec<&str> = map.keys().map(String::as_str).collect();
    warnings.push(unanalyzable_warning(
        file,
        format!(
            "unsupported Nx input object ({}) in `{file}`",
            keys.join(", ")
        ),
    ));
}

fn expand_nx_fileset(
    raw: &str,
    project: &NxProject<'_>,
    file: &str,
    warnings: &mut Vec<Warning>,
) -> (NxScope, TaskGlob) {
    let (negated, body) = raw
        .strip_prefix('!')
        .map_or((false, raw), |rest| (true, rest.trim()));
    // The leading token picks the directory and the scope. Anything else is read as
    // project-relative.
    let (scope, base, rest) = if let Some(rest) = token_rest(body, "{workspaceRoot}") {
        (NxScope::Workspace, "", rest)
    } else {
        let rest = token_rest(body, "{projectRoot}").unwrap_or(body);
        (NxScope::Project, project.root, rest)
    };
    let literal = is_literal(
        &rest
            .replace("{projectRoot}", "")
            .replace("{projectName}", ""),
    );
    let name = match project.name {
        Some(name) => globset::escape(name),
        None => {
            if rest.contains("{projectName}") {
                warnings.push(unanalyzable_warning(
                    file,
                    format!("no `name` for `{{projectName}}` in `{raw}`; matching any name"),
                ));
            }
            "*".to_string()
        }
    };
    let pattern = rest
        .replace("{projectRoot}", &globset::escape(project.root))
        .replace("{projectName}", &name);
    (
        scope,
        TaskGlob::with_literal(negated, base, pattern, literal),
    )
}

/// The pattern under a leading `token`; a bare token means everything under it.
fn token_rest<'a>(body: &'a str, token: &str) -> Option<&'a str> {
    match body.strip_prefix(token)? {
        "" => Some("**"),
        rest => rest.strip_prefix('/'),
    }
}
