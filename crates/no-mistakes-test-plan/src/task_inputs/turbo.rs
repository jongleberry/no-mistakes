use super::compile::compile_file_set;
use super::patterns::{normalize_project_root, normalize_rel_path, FileSet, Tool};
use super::turbo_expand::expand_inputs;
use super::turbo_list::input_list;
use super::turbo_task::task_sets;
use super::TaskInputView;
use no_mistakes_core::tests::Warning;
use no_mistakes_rule_kernel::config::ci_checks::TurboTaskInputRef;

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
        let list = input_list(global, &root_file, "globalDependencies", warnings);
        let expanded = expand_inputs(&list.strings, "", None, &root_file, warnings);
        if !expanded.globs.is_empty() {
            groups.push(compile_file_set(
                Tool::Turbo,
                &expanded.globs,
                None,
                &root_file,
                warnings,
            ));
        }
        if list.unreadable {
            groups.push(FileSet::everything());
        }
    }

    let project_root = normalize_project_root(spec.project_root.as_deref());
    groups.extend(task_sets(
        cache,
        spec,
        &root_json,
        &root_file,
        &project_root,
        warnings,
    ));
    groups
}
