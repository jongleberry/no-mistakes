use super::patterns::{
    compile_file_set, normalize_project_root, normalize_rel_path, FileSet, Tool,
};
use super::turbo_expand::{package_config_globs, signed_glob, task_globs};
use super::{unanalyzable_warning, TaskInputView};
use crate::tests::Warning;
use no_mistakes_rule_kernel::config::ci_checks::TurboTaskInputRef;
use serde_json::{Map, Value};

const DEFAULT_TURBO_CONFIG: &str = "turbo.json";

pub(super) fn compile_turbo(
    cache: &TaskInputView<'_>,
    spec: &TurboTaskInputRef,
    warnings: &mut Vec<Warning>,
) -> Vec<FileSet> {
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
            let globs: Vec<_> = patterns.iter().map(|p| signed_glob(p, "")).collect();
            groups.push(compile_file_set(Tool::Turbo, &globs, &root_file, warnings));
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
                    // A package task inherits the root task's `inputs` unless it sets its own.
                    let (raw, file) = match &root_raw_inputs {
                        Some(root_raw) if !pkg_task.contains_key("inputs") => {
                            (root_raw.clone(), &root_file)
                        }
                        _ => (
                            extract_task_inputs(pkg_task, &pkg_file, &spec.task, warnings),
                            &pkg_file,
                        ),
                    };
                    let parent = root_raw_inputs.as_deref();
                    let globs = task_globs(&raw, &project_root, parent, file, warnings);
                    groups.push(compile_file_set(Tool::Turbo, &globs, file, warnings));
                    groups.push(package_configs(&project_root, file, warnings));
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
            let globs = task_globs(&raw, &project_root, None, &root_file, warnings);
            groups.push(compile_file_set(Tool::Turbo, &globs, &root_file, warnings));
            groups.push(package_configs(&project_root, &root_file, warnings));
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

fn package_configs(project_root: &str, file: &str, warnings: &mut Vec<Warning>) -> FileSet {
    let globs = package_config_globs(project_root);
    compile_file_set(Tool::Turbo, &globs, file, warnings)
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
        // An empty list means the default: every file in the package.
        Some(value) if !value.as_array().is_some_and(Vec::is_empty) => {
            extract_string_list(value, file, &format!("tasks.{task_name}.inputs"), warnings)
        }
        _ => vec!["$TURBO_DEFAULT$".to_string()],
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
