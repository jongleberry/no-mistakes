use super::patterns::{join_project_root, normalize_rel_path};
use super::unanalyzable_warning;
use crate::tests::Warning;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn expand_nx_list(
    items: &[Value],
    named_inputs: &BTreeMap<String, Vec<Value>>,
    project_root: &str,
    file: &str,
    visited: &mut BTreeSet<String>,
    out: &mut Vec<String>,
    warnings: &mut Vec<Warning>,
) {
    for item in items {
        match item {
            Value::String(text) => expand_nx_string(
                text,
                named_inputs,
                project_root,
                file,
                visited,
                out,
                warnings,
            ),
            Value::Object(map) => expand_nx_object(map, project_root, file, out, warnings),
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
    project_root: &str,
    file: &str,
    visited: &mut BTreeSet<String>,
    out: &mut Vec<String>,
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
        expand_nx_list(
            entries,
            named_inputs,
            project_root,
            file,
            visited,
            out,
            warnings,
        );
        visited.remove(trimmed);
        return;
    }
    out.push(expand_nx_fileset(trimmed, project_root));
}

fn expand_nx_object(
    map: &Map<String, Value>,
    project_root: &str,
    file: &str,
    out: &mut Vec<String>,
    warnings: &mut Vec<Warning>,
) {
    if map.len() == 1 {
        if let Some(fileset) = map.get("fileset").and_then(Value::as_str) {
            out.push(expand_nx_fileset(fileset.trim(), project_root));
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

fn expand_nx_fileset(raw: &str, project_root: &str) -> String {
    let (negated, body) = raw
        .strip_prefix('!')
        .map_or((false, raw), |rest| (true, rest.trim()));
    let resolved = if let Some(rest) = body.strip_prefix("{workspaceRoot}/") {
        normalize_rel_path(rest)
    } else if body == "{workspaceRoot}" {
        "**".to_string()
    } else if let Some(rest) = body.strip_prefix("{projectRoot}/") {
        join_project_root(project_root, rest)
    } else if body == "{projectRoot}" {
        join_project_root(project_root, "**")
    } else {
        join_project_root(project_root, body)
    };
    if negated {
        format!("!{resolved}")
    } else {
        resolved
    }
}
