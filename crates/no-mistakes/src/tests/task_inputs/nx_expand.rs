use super::nx_fileset::{expand_nx_fileset, NxEntry, NxProject};
use super::unanalyzable_warning;
use crate::tests::Warning;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn expand_nx_list(
    items: &[Value],
    named_inputs: &BTreeMap<String, Vec<Value>>,
    project: &NxProject<'_>,
    file: &str,
    visited: &mut BTreeSet<String>,
    out: &mut Vec<NxEntry>,
    warnings: &mut Vec<Warning>,
) {
    for item in items {
        match item {
            Value::String(text) => {
                expand_nx_string(text, named_inputs, project, file, visited, out, warnings);
            }
            Value::Object(map) => {
                expand_nx_object(map, named_inputs, project, file, visited, out, warnings);
            }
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
    out: &mut Vec<NxEntry>,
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
    // `default` is every project file unless the workspace redefines it.
    let fileset = if trimmed == "default" {
        "{projectRoot}/**/*"
    } else {
        raw
    };
    out.extend(expand_nx_fileset(fileset, project, file, warnings));
}

fn expand_nx_object(
    map: &Map<String, Value>,
    named_inputs: &BTreeMap<String, Vec<Value>>,
    project: &NxProject<'_>,
    file: &str,
    visited: &mut BTreeSet<String>,
    out: &mut Vec<NxEntry>,
    warnings: &mut Vec<Warning>,
) {
    let text = |key: &str| map.get(key).and_then(Value::as_str);
    let cross_project =
        map.get("dependencies") == Some(&Value::Bool(true)) || map.contains_key("projects");
    if !cross_project {
        if let Some(fileset) = text("fileset") {
            out.extend(expand_nx_fileset(fileset, project, file, warnings));
            return;
        }
        if let Some(input) = text("input") {
            expand_nx_string(input, named_inputs, project, file, visited, out, warnings);
            return;
        }
        if let Some(json) = text("json") {
            if map.contains_key("fields") || map.contains_key("excludeFields") {
                warnings.push(unanalyzable_warning(
                    file,
                    format!(
                        "Nx hashes only some fields of `{json}` in `{file}`; selecting on any \
                         change to it"
                    ),
                ));
            }
            out.extend(expand_nx_fileset(json, project, file, warnings));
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
