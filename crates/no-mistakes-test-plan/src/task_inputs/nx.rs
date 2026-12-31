use super::nx_cross::compile_cross;
use super::nx_expand::Expansion;
use super::nx_fileset::{compile_scopes, NxProject};
use super::nx_referencing::Referencing;
use super::patterns::{normalize_project_root, normalize_rel_path, FileSet};
use super::{unanalyzable_warning, TaskInputView};
use no_mistakes_core::tests::Warning;
use no_mistakes_rule_kernel::config::ci_checks::NxTaskInputRef;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

const DEFAULT_NX_CONFIG: &str = "nx.json";

pub(super) fn compile_nx(
    cache: &TaskInputView<'_>,
    spec: &NxTaskInputRef,
    warnings: &mut Vec<Warning>,
) -> Vec<FileSet> {
    let nx_file = normalize_rel_path(spec.config.as_deref().unwrap_or(DEFAULT_NX_CONFIG));
    let nx_json = match cache.load_json_object(&nx_file) {
        Ok(value) => value,
        Err(warning) => {
            warnings.push(warning);
            return Vec::new();
        }
    };
    let workspace_inputs = extract_named_inputs(&nx_json, &nx_file, warnings);
    let mut named_inputs = workspace_inputs.clone();

    let project_file = spec.project.as_deref().map(normalize_rel_path);
    let project_json = match project_file.as_deref() {
        Some(path) => match cache.load_json_object(path) {
            Ok(value) => {
                named_inputs.extend(extract_named_inputs(&value, path, warnings));
                Some(value)
            }
            Err(warning) => {
                warnings.push(warning);
                return Vec::new();
            }
        },
        None => None,
    };

    let project_root = resolve_project_root(spec, project_file.as_deref(), project_json.as_deref());
    let Some((raw_inputs, owner_file)) = resolve_target_inputs(
        &nx_json,
        &nx_file,
        project_json.as_deref(),
        project_file.as_deref(),
        &spec.target,
        &named_inputs,
        warnings,
    ) else {
        return Vec::new();
    };

    let project = NxProject {
        name: project_json
            .as_deref()
            .and_then(|doc| doc.get("name"))
            .and_then(Value::as_str),
        root: &project_root,
    };
    let mut expansion = Expansion::new(&named_inputs, &project, owner_file, warnings);
    expansion.list(&raw_inputs);
    let (entries, cross) = (expansion.entries, expansion.cross);
    let mut sets = compile_scopes(entries, &project_root, owner_file, warnings);
    let from = Referencing {
        nx_json: &nx_json,
        nx_file: &nx_file,
        workspace_inputs: &workspace_inputs,
        project_file: project_file.as_deref(),
        project_root: &project_root,
        explicit_root: spec.project_root.is_some(),
        file: owner_file,
    };
    let other_projects = compile_cross(cache, &from, &cross, &sets, warnings);
    sets.extend(other_projects);
    sets
}

fn resolve_project_root(
    spec: &NxTaskInputRef,
    project_file: Option<&str>,
    project_json: Option<&Value>,
) -> String {
    if let Some(root) = spec.project_root.as_deref() {
        return normalize_project_root(Some(root));
    }
    if let Some(root) = project_json
        .and_then(|doc| doc.get("root"))
        .and_then(Value::as_str)
    {
        return normalize_project_root(Some(root));
    }
    let parent = project_file
        .and_then(|path| Path::new(path).parent())
        .and_then(|path| path.to_str());
    normalize_project_root(parent)
}

fn resolve_target_inputs<'a>(
    nx_json: &'a Value,
    nx_file: &'a str,
    project_json: Option<&'a Value>,
    project_file: Option<&'a str>,
    target: &str,
    named_inputs: &BTreeMap<String, Vec<Value>>,
    warnings: &mut Vec<Warning>,
) -> Option<(Vec<Value>, &'a str)> {
    let project_owner = project_file.unwrap_or(nx_file);
    let project_target = project_json
        .and_then(|doc| doc.get("targets"))
        .and_then(Value::as_object)
        .and_then(|targets| targets.get(target))
        .and_then(Value::as_object);
    if let Some(raw_inputs) = project_target.and_then(|obj| obj.get("inputs")) {
        return match raw_inputs.as_array() {
            Some(inputs) => Some((inputs.clone(), project_owner)),
            None => {
                warnings.push(unanalyzable_warning(
                    project_owner,
                    format!("expected array for `targets.{target}.inputs` in `{project_owner}`"),
                ));
                None
            }
        };
    }
    let default_target = nx_json
        .get("targetDefaults")
        .and_then(Value::as_object)
        .and_then(|defaults| defaults.get(target))
        .and_then(Value::as_object);
    if let Some(raw_inputs) = default_target.and_then(|obj| obj.get("inputs")) {
        return match raw_inputs.as_array() {
            Some(inputs) => Some((inputs.clone(), nx_file)),
            None => {
                warnings.push(unanalyzable_warning(
                    nx_file,
                    format!("expected array for `targetDefaults.{target}.inputs` in `{nx_file}`"),
                ));
                None
            }
        };
    }
    if project_target.is_some() || default_target.is_some() {
        let fallback = if named_inputs.contains_key("default") {
            Value::String("default".to_string())
        } else {
            Value::String("{projectRoot}/**/*".to_string())
        };
        // Nx's default inputs also hash `default` in every dependency.
        let dependencies = Value::String("^default".to_string());
        return Some((vec![fallback, dependencies], project_owner));
    }
    warnings.push(unanalyzable_warning(
        project_owner,
        format!("Nx target `{target}` not found in `{project_owner}` or `{nx_file}`"),
    ));
    None
}

fn extract_named_inputs(
    doc: &Value,
    file: &str,
    warnings: &mut Vec<Warning>,
) -> BTreeMap<String, Vec<Value>> {
    let mut out = BTreeMap::new();
    let Some(raw) = doc.get("namedInputs") else {
        return out;
    };
    let Some(map) = raw.as_object() else {
        warnings.push(unanalyzable_warning(
            file,
            format!("expected object for `namedInputs` in `{file}`"),
        ));
        return out;
    };
    for (name, value) in map {
        if let Some(items) = value.as_array() {
            out.insert(name.clone(), items.clone());
        } else {
            warnings.push(unanalyzable_warning(
                file,
                format!("expected array for `namedInputs.{name}` in `{file}`"),
            ));
        }
    }
    out
}
