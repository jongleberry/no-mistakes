use super::patterns::{
    compile_pattern_list, join_project_root, normalize_project_root, normalize_rel_path,
    OrderedPattern,
};
use super::{unanalyzable_warning, TaskInputCache};
use crate::tests::Warning;
use no_mistakes_rule_kernel::config::ci_checks::TurboTaskInputRef;
use serde_json::{Map, Value};

const DEFAULT_TURBO_CONFIG: &str = "turbo.json";

pub(super) fn compile_turbo(
    cache: &mut TaskInputCache<'_>,
    spec: &TurboTaskInputRef,
    warnings: &mut Vec<Warning>,
) -> Vec<Vec<OrderedPattern>> {
    let root_file = normalize_rel_path(spec.config.as_deref().unwrap_or(DEFAULT_TURBO_CONFIG));
    let root_json = match cache.load_json_object(&root_file) {
        Ok(value) => value,
        Err(warning) => {
            warnings.push(warning);
            return Vec::new();
        }
    };
    let mut groups = Vec::new();
    if let Some(global) = root_json.get("globalDependencies") {
        let patterns = extract_string_list(global, &root_file, "globalDependencies", warnings);
        if !patterns.is_empty() {
            groups.push(compile_pattern_list(&patterns, &root_file, warnings));
        }
    }

    let project_root = normalize_project_root(spec.project_root.as_deref());
    let root_task = lookup_task(&root_json, spec.package.as_deref(), &spec.task);
    let root_raw_inputs =
        root_task.map(|task| extract_task_inputs(task, &root_file, &spec.task, warnings));

    if let Some(pkg_config) = spec.package_config.as_deref() {
        let pkg_file = normalize_rel_path(pkg_config);
        match cache.load_json_object(&pkg_file) {
            Ok(pkg_json) => {
                if let Some(pkg_task) = lookup_task(&pkg_json, spec.package.as_deref(), &spec.task)
                {
                    let pkg_raw = extract_task_inputs(pkg_task, &pkg_file, &spec.task, warnings);
                    let expanded = expand_turbo_inputs(
                        &pkg_raw,
                        &project_root,
                        root_raw_inputs.as_deref(),
                        &pkg_file,
                        warnings,
                    );
                    groups.push(compile_pattern_list(&expanded, &pkg_file, warnings));
                    return groups;
                }
            }
            Err(warning) => {
                warnings.push(warning);
                return groups;
            }
        }
    }

    match root_raw_inputs {
        Some(raw) => {
            let expanded = expand_turbo_inputs(&raw, &project_root, None, &root_file, warnings);
            groups.push(compile_pattern_list(&expanded, &root_file, warnings));
        }
        None => warnings.push(unanalyzable_warning(
            &root_file,
            format!(
                "Turbo task `{}` not found in `{root_file}`",
                display_task_name(spec)
            ),
        )),
    }
    groups
}

fn display_task_name(spec: &TurboTaskInputRef) -> String {
    match spec.package.as_deref() {
        Some(pkg) => format!("{pkg}#{}", spec.task),
        None => spec.task.clone(),
    }
}

fn lookup_task<'a>(
    doc: &'a Value,
    package: Option<&str>,
    task: &str,
) -> Option<&'a Map<String, Value>> {
    let tasks = doc
        .get("tasks")
        .or_else(|| doc.get("pipeline"))
        .and_then(Value::as_object)?;
    if let Some(pkg) = package {
        let qualified = format!("{pkg}#{task}");
        if let Some(entry) = tasks.get(&qualified).and_then(Value::as_object) {
            return Some(entry);
        }
    }
    tasks.get(task).and_then(Value::as_object)
}

fn extract_task_inputs(
    task_obj: &Map<String, Value>,
    file: &str,
    task_name: &str,
    warnings: &mut Vec<Warning>,
) -> Vec<String> {
    match task_obj.get("inputs") {
        Some(value) => {
            extract_string_list(value, file, &format!("tasks.{task_name}.inputs"), warnings)
        }
        None => vec!["$TURBO_DEFAULT$".to_string()],
    }
}

fn extract_string_list(
    value: &Value,
    file: &str,
    field: &str,
    warnings: &mut Vec<Warning>,
) -> Vec<String> {
    let Some(items) = value.as_array() else {
        warnings.push(unanalyzable_warning(
            file,
            format!("expected array for `{field}` in `{file}`"),
        ));
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if let Some(text) = item.as_str() {
            out.push(text.to_string());
        } else {
            warnings.push(unanalyzable_warning(
                file,
                format!("unsupported non-string entry in `{field}` of `{file}`"),
            ));
        }
    }
    out
}

fn expand_turbo_inputs(
    raw: &[String],
    project_root: &str,
    extends_inputs: Option<&[String]>,
    file: &str,
    warnings: &mut Vec<Warning>,
) -> Vec<String> {
    let mut out = Vec::new();
    for entry in raw {
        let trimmed = entry.trim();
        let (negated, body) = trimmed
            .strip_prefix('!')
            .map_or((false, trimmed), |rest| (true, rest.trim()));
        if body == "$TURBO_EXTENDS$" && !negated {
            match extends_inputs {
                Some(parent) => out.extend(expand_turbo_inputs(
                    parent,
                    project_root,
                    None,
                    file,
                    warnings,
                )),
                None => warnings.push(unanalyzable_warning(
                    file,
                    format!("`$TURBO_EXTENDS$` in `{file}` has no parent task inputs to extend"),
                )),
            }
            continue;
        }
        let resolved = if body == "$TURBO_DEFAULT$" {
            join_project_root(project_root, "**")
        } else if let Some(rest) = body.strip_prefix("$TURBO_ROOT$/") {
            normalize_rel_path(rest)
        } else if body == "$TURBO_ROOT$" {
            "**".to_string()
        } else if body.contains("$TURBO_") {
            warnings.push(unanalyzable_warning(
                file,
                format!("unsupported Turbo input token `{entry}` in `{file}`"),
            ));
            continue;
        } else {
            join_project_root(project_root, body)
        };
        out.push(if negated {
            format!("!{resolved}")
        } else {
            resolved
        });
    }
    out
}
