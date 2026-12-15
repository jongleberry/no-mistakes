use super::environment::framework_name;
use super::relative_path;
use crate::tests::configured_plan_candidates::{
    group_candidates, merge_selected, selected_from_paths, CandidateContext,
};
use crate::tests::{SelectedTest, TestFramework, Warning};
use no_mistakes::codebase::test_discovery::DiscoveredTests;
use no_mistakes::config::v2::schema::NoMistakesConfig;
use no_mistakes::config::v2::schema::TestPlanGroupType;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

mod dotnet;
#[cfg(test)]
use dotnet::{
    explicit_test_projects as explicit_dotnet_test_projects,
    project_is_test as dotnet_project_is_test,
};
mod path;
use path::normalize_config_path;

#[derive(Clone, Copy)]
pub(super) struct NativeFallbackScope<'a> {
    pub(super) framework: TestFramework,
    pub(super) root: &'a Path,
    pub(super) config: &'a NoMistakesConfig,
    pub(super) all_tests: &'a [PathBuf],
    pub(super) discovered: &'a DiscoveredTests,
    pub(super) visible_paths: &'a [PathBuf],
    pub(super) allow_full_suite_fallback: bool,
}

pub(super) struct NativeFallbackSelectionInputs<'a> {
    pub(super) scope: NativeFallbackScope<'a>,
    pub(super) changed_files: &'a [PathBuf],
    pub(super) deleted_files: &'a [PathBuf],
    pub(super) selected_map: &'a BTreeMap<PathBuf, SelectedTest>,
    pub(super) extra_traced_changed_files: &'a HashSet<String>,
    pub(super) keep_all_owners: &'a mut HashSet<String>,
    pub(super) used: &'a HashSet<String>,
}

pub(super) fn native_traceable_changed_files(
    framework: TestFramework,
    context: CandidateContext<'_>,
) -> HashSet<String> {
    if !super::native_fallback_lang::is_native_framework(framework) {
        return HashSet::new();
    }
    let mut warnings: Vec<Warning> = Vec::new();
    let mut warnings_seen = HashSet::new();
    group_candidates(
        TestPlanGroupType::Dependencies,
        framework,
        context,
        &mut warnings,
        &mut warnings_seen,
    )
    .into_iter()
    .flat_map(|test| test.reasons.into_iter().map(|reason| reason.changed_file))
    .collect()
}

pub(super) fn native_fallback_selection(
    inputs: NativeFallbackSelectionInputs<'_>,
) -> Option<(String, Vec<SelectedTest>)> {
    let NativeFallbackSelectionInputs {
        scope,
        changed_files,
        deleted_files,
        selected_map,
        extra_traced_changed_files,
        used,
        keep_all_owners,
    } = inputs;
    let NativeFallbackScope {
        framework,
        root,
        config,
        ..
    } = scope;
    let triggers = untraced_native_changes(
        framework,
        root,
        config,
        changed_files,
        deleted_files,
        selected_map,
        extra_traced_changed_files,
    );
    if triggers.is_empty() {
        return None;
    }

    let mut native_candidates: BTreeMap<String, SelectedTest> = BTreeMap::new();
    for trigger_file in &triggers {
        let fallback_tests = native_fallback_tests(scope, trigger_file);
        for candidate in selected_from_paths(
            root,
            &fallback_tests,
            "native source fallback",
            Some(trigger_file),
        ) {
            if used.contains(&candidate.test_file) {
                if framework == TestFramework::Dotnet {
                    keep_all_owners.insert(candidate.test_file);
                }
                continue;
            }
            native_candidates
                .entry(candidate.test_file.clone())
                .and_modify(|entry| merge_selected(entry, &candidate))
                .or_insert(candidate);
        }
    }
    if native_candidates.is_empty() {
        return None;
    }

    let trigger_list = triggers
        .iter()
        .map(|trigger| format!("`{}`", relative_path(root, trigger)))
        .collect::<Vec<_>>()
        .join(", ");
    let reason = format!(
        "{} source impact for {} could not be determined; falling back to discovered {} tests",
        framework_name(framework),
        trigger_list,
        framework_name(framework)
    );
    Some((reason, native_candidates.into_values().collect()))
}

pub(super) fn untraced_native_changes(
    framework: TestFramework,
    root: &Path,
    config: &NoMistakesConfig,
    changed_files: &[PathBuf],
    deleted_files: &[PathBuf],
    selected_map: &BTreeMap<PathBuf, SelectedTest>,
    extra_traced_changed_files: &HashSet<String>,
) -> Vec<PathBuf> {
    if !super::native_fallback_lang::is_native_framework(framework) {
        return Vec::new();
    }

    let mut traced_changed_files: HashSet<String> = selected_map
        .values()
        .flat_map(|test| {
            test.reasons
                .iter()
                .map(|reason| slash_path(&reason.changed_file))
        })
        .collect();
    traced_changed_files.extend(extra_traced_changed_files.iter().cloned());

    let mut triggers = BTreeSet::new();
    for changed in changed_files.iter().chain(deleted_files.iter()) {
        let rel = slash_path(&relative_path(root, changed));
        if is_native_source_or_project_change(framework, root, config, &rel)
            && !traced_changed_files.contains(&rel)
        {
            triggers.insert(changed.clone());
        }
    }
    triggers.into_iter().collect()
}

mod scope;
mod targets;
use scope::is_native_source_or_project_change;
pub(super) use scope::native_fallback_tests;
use targets::*;

pub(super) fn slash_path(path: &str) -> String {
    no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(path))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
