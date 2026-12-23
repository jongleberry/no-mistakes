//! The inputs Turbo hashes for one task, after package configuration inheritance: the root
//! `turbo.json`, then each `extends` entry, then the package's own file.

use super::compile::compile_file_set;
use super::patterns::{normalize_rel_path, FileSet, TaskGlob, Tool};
use super::turbo_expand::{expand_inputs, PACKAGE_CONFIG_INPUTS};
use super::turbo_list::task_inputs;
use super::{unanalyzable_warning, TaskInputView};
use crate::tests::Warning;
use no_mistakes_rule_kernel::config::ci_checks::TurboTaskInputRef;
use serde_json::{Map, Value};

pub(super) fn task_sets(
    cache: &TaskInputView<'_>,
    spec: &TurboTaskInputRef,
    root_json: &Value,
    root_file: &str,
    project_root: &str,
    warnings: &mut Vec<Warning>,
) -> Vec<FileSet> {
    let package = spec.package.as_deref();
    let package_config = match spec.package_config.as_deref().map(normalize_rel_path) {
        Some(file) => match cache.load_json_object(&file) {
            Ok(json) => Some((json, file)),
            Err(warning) => {
                warnings.push(warning);
                return Vec::new();
            }
        },
        None => None,
    };
    let root_task = lookup_task(root_json, package, &spec.task);
    let mut owner = root_task.map(|task| (task, root_file));
    let mut parent = None;
    // `"extends": false` cuts off everything the package would inherit.
    let mut reset = false;

    if let Some((pkg_json, pkg_file)) = &package_config {
        let pkg_task = lookup_task(pkg_json, package, &spec.task);
        reset = pkg_task.and_then(|task| task.get("extends")) == Some(&Value::Bool(false));
        let own_list = pkg_task.and_then(|task| task.get("inputs"));
        if !reset && extends_another_package(pkg_json) && !is_self_contained(own_list) {
            warnings.push(unanalyzable_warning(
                pkg_file,
                format!(
                    "`{pkg_file}` extends other package configurations, which are not read; \
                     selecting every file for task `{}`",
                    spec.task
                ),
            ));
            return vec![FileSet::everything()];
        }
        if let Some(task) = pkg_task {
            if reset && task.keys().all(|key| key == "extends") {
                warnings.push(unanalyzable_warning(
                    pkg_file,
                    format!(
                        "`\"extends\": false` removes task `{}` from `{pkg_file}`; selecting the \
                         package's files",
                        spec.task
                    ),
                ));
            }
            if !reset {
                parent = root_task.filter(|root| root.contains_key("inputs"));
            }
            // A package task inherits the root task's `inputs` unless it sets its own.
            if reset || own_list.is_some() || owner.is_none() {
                owner = Some((task, pkg_file));
            }
        }
    }

    let Some((task, file)) = owner else {
        let name = package.map_or_else(
            || spec.task.clone(),
            |package| format!("{package}#{}", spec.task),
        );
        warnings.push(unanalyzable_warning(
            root_file,
            format!("Turbo task `{name}` not found in `{root_file}`"),
        ));
        return Vec::new();
    };
    let mut list = task_inputs(task, file, &spec.task, warnings);
    if reset {
        // There is nothing to extend, and Turbo reads an empty list as the default.
        list.strings.retain(|entry| entry != "$TURBO_EXTENDS$");
        if list.strings.is_empty() && !list.unreadable {
            list.strings.push("$TURBO_DEFAULT$".to_string());
        }
    }
    let parent = parent
        .filter(|_| list.strings.iter().any(|s| s.contains("$TURBO_EXTENDS$")))
        .map(|root| task_inputs(root, root_file, &spec.task, warnings));
    let strings = parent.as_ref().map(|parent| parent.strings.as_slice());
    let expanded = expand_inputs(&list.strings, project_root, strings, file, warnings);

    let default = expanded.default.then_some(project_root);
    let inputs = compile_file_set(Tool::Turbo, &expanded.globs, default, file, warnings);
    let configs = package_configs(&inputs, project_root, file, warnings);
    let mut sets = vec![inputs, configs];
    if list.unreadable || parent.is_some_and(|parent| parent.unreadable) {
        sets.push(FileSet::everything());
    }
    sets
}

/// The package's own configuration files, which Turbo documents as inputs no list can exclude.
fn package_configs(
    inputs: &FileSet,
    project_root: &str,
    file: &str,
    warnings: &mut Vec<Warning>,
) -> FileSet {
    let globs: Vec<_> = PACKAGE_CONFIG_INPUTS
        .iter()
        .map(|name| TaskGlob::new(Tool::Turbo, false, project_root, name))
        .collect();
    let excluded = PACKAGE_CONFIG_INPUTS.iter().any(|name| {
        let path = [project_root, name].join("/");
        inputs.excludes(path.trim_start_matches('/'))
    });
    if excluded {
        warnings.push(unanalyzable_warning(
            file,
            "Turbo documents `package.json` and `turbo.json` as inputs no exclusion removes; \
             still selecting them",
        ));
    }
    compile_file_set(Tool::Turbo, &globs, None, file, warnings)
}

fn extends_another_package(config: &Value) -> bool {
    config
        .get("extends")
        .and_then(Value::as_array)
        .is_some_and(|entries| entries.iter().any(|entry| entry.as_str() != Some("//")))
}

/// The list replaces whatever it would inherit, so the inherited lists do not matter.
fn is_self_contained(inputs: Option<&Value>) -> bool {
    inputs.and_then(Value::as_array).is_some_and(|items| {
        items
            .iter()
            .all(|item| item.as_str() != Some("$TURBO_EXTENDS$"))
    })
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
