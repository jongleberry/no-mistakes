use super::super::vitest_setup_fallback::scope::unnamed_project_owns_target;
use super::AliasFallback;
use crate::configured_plan_candidates::{merge_selected, stable_take};
use no_mistakes_core::codebase::test_discovery::{
    self, compile_any_folder_filter, DiscoveredTests, TestExecutionTarget, TestRunner,
};
use no_mistakes_core::integration_tests::types::ConfigProject;
use no_mistakes_core::tests::plan::relative_path;
use no_mistakes_core::tests::{GroupTruncation, SelectedTest, TestPlanGroupResult};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub(crate) fn is_vite_aliasable_module(path: &Path) -> bool {
    if no_mistakes_core::codebase::ts_source::is_oxc_runtime_source_path(path) {
        return true;
    }
    let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    if matches!(
        file_name,
        "package.json" | "package-lock.json" | "tsconfig.json" | "jsconfig.json"
    ) || file_name.starts_with("tsconfig.")
        || file_name.starts_with("jsconfig.")
    {
        return false;
    }
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "css" | "scss" | "sass" | "less" | "vue" | "svelte" | "svg" | "json"
            )
        })
}

pub(super) fn owned_tests<'a>(
    root: &Path,
    project: &ConfigProject,
    discovered: &'a DiscoveredTests,
    owner_known: bool,
) -> Vec<(&'a PathBuf, Vec<TestExecutionTarget>)> {
    if !owner_known {
        return discovered
            .tests
            .iter()
            .map(|test| {
                let targets = discovered
                    .targets_by_path
                    .get(test)
                    .cloned()
                    .unwrap_or_default();
                (test, targets)
            })
            .collect();
    }
    let named = project.runner_project_arg.is_some();
    let scope_filter = (!named)
        .then(|| test_discovery::runner_candidate_filter(TestRunner::Vitest, project).ok())
        .flatten();
    let any_folder = (!named)
        .then(|| compile_any_folder_filter(project).ok().flatten())
        .flatten();
    discovered
        .tests
        .iter()
        .filter_map(|test| {
            if !named {
                let filter = scope_filter.as_ref()?;
                let rel = relative_path(root, test);
                if !std::iter::once(filter)
                    .chain(&any_folder)
                    .any(|f| f.is_match(&rel))
                {
                    return None;
                }
            }
            let targets = discovered.targets_by_path.get(test)?;
            let matching = matching_targets(project, targets, named);
            (!matching.is_empty()).then_some((test, matching))
        })
        .collect()
}

fn matching_targets(
    project: &ConfigProject,
    targets: &[TestExecutionTarget],
    named: bool,
) -> Vec<TestExecutionTarget> {
    if named {
        return targets
            .iter()
            .filter(|t| {
                t.runner == "vitest"
                    && t.config.as_deref() == project.command_config()
                    && t.project == project.runner_project_arg
            })
            .cloned()
            .collect();
    }
    if !unnamed_project_owns_target(project, targets, "vitest") {
        return Vec::new();
    }
    let has_metadata = targets
        .iter()
        .any(|t| t.runner == "vitest" && (t.config.is_some() || t.project.is_some()));
    targets
        .iter()
        .filter(|t| {
            t.runner == "vitest"
                && (!has_metadata
                    || (t.config.as_deref() == project.command_config() && t.project.is_none()))
        })
        .cloned()
        .collect()
}

pub(crate) struct ConfiguredSelection<'a> {
    pub(crate) used: &'a mut HashSet<String>,
    pub(crate) selected_map: &'a mut BTreeMap<PathBuf, SelectedTest>,
    pub(crate) group_results: &'a mut Vec<TestPlanGroupResult>,
    pub(crate) fallback_reasons: &'a mut Vec<String>,
}

pub(crate) fn apply_configured(
    root: &Path,
    all_tests: &[PathBuf],
    limit: Option<usize>,
    fallback: AliasFallback,
    out: ConfiguredSelection<'_>,
) {
    let mut new_candidates = Vec::new();
    for test in fallback.candidates {
        let path = no_mistakes_core::config::resolve(root, Path::new(&test.test_file));
        if let Some(existing) = out.selected_map.get_mut(&path) {
            merge_selected(existing, &test);
        } else {
            new_candidates.push(test);
        }
    }
    let count = new_candidates.len();
    let picked = stable_take(new_candidates, limit.unwrap_or(count));
    for test in &picked {
        out.used.insert(test.test_file.clone());
        let path = no_mistakes_core::config::resolve(root, Path::new(&test.test_file));
        out.selected_map.insert(path, test.clone());
    }
    if count > 0 {
        out.group_results.push(TestPlanGroupResult {
            r#type: "dependencies".to_string(),
            truncation: GroupTruncation::new(picked.len(), count),
            selected: picked.iter().map(|test| test.test_file.clone()).collect(),
            remaining: all_tests.len().saturating_sub(out.used.len()),
            limit,
        });
    }
    if !out.fallback_reasons.contains(&fallback.reason) {
        out.fallback_reasons.push(fallback.reason);
    }
}
