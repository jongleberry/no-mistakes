use super::environment::framework_name;
use super::native_fallback_lang::is_python_helper_name;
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
pub(super) use path::normalize_config_path;

#[derive(Clone, Copy)]
pub(super) struct NativeFallbackScope<'a> {
    pub(super) framework: TestFramework,
    pub(super) root: &'a Path,
    pub(super) config: &'a NoMistakesConfig,
    pub(super) all_tests: &'a [PathBuf],
    pub(super) discovered: &'a DiscoveredTests,
    pub(super) visible_paths: &'a [PathBuf],
    pub(super) allow_full_suite_fallback: bool,
    pub(super) unknown_users: Option<UnknownUsers<'a>>,
}

pub(super) struct NativeFallbackSelectionInputs<'a> {
    pub(super) scope: NativeFallbackScope<'a>,
    pub(super) changed_files: &'a [PathBuf],
    pub(super) deleted_files: &'a [PathBuf],
    pub(super) selected_map: &'a BTreeMap<PathBuf, SelectedTest>,
    pub(super) extra_traced_changed_files: &'a HashSet<String>,
    pub(super) owners: &'a mut super::dotnet_owners::Owners,
    pub(super) used: &'a HashSet<String>,
}

pub(super) fn native_dependency_candidates(
    framework: TestFramework,
    context: CandidateContext<'_>,
) -> Vec<SelectedTest> {
    if !super::native_fallback_lang::is_native_framework(framework) {
        return Vec::new();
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
        owners,
    } = inputs;
    let NativeFallbackScope {
        framework, root, ..
    } = scope;
    let triggers = untraced_native_changes(
        scope,
        [changed_files, deleted_files],
        selected_map,
        extra_traced_changed_files,
    );
    if triggers.is_empty() {
        return None;
    }

    let mut native_candidates: BTreeMap<String, SelectedTest> = BTreeMap::new();
    for (trigger_file, unknown) in &triggers {
        let mut fallback_tests = native_fallback_tests(scope, trigger_file, owners);
        for file in unknown {
            fallback_tests.extend(native_fallback_tests(scope, file, owners));
        }
        fallback_tests.sort_unstable();
        fallback_tests.dedup();
        for candidate in selected_from_paths(
            root,
            &fallback_tests,
            "native source fallback",
            Some(trigger_file),
        ) {
            if used.contains(&candidate.test_file) {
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

    let list = |files: BTreeSet<&PathBuf>| {
        let names = files.into_iter();
        let names = names.map(|file| format!("`{}`", relative_path(root, file)));
        names.collect::<Vec<_>>().join(", ")
    };
    let unknown: BTreeSet<_> = triggers.values().flatten().collect();
    let cause = if unknown.is_empty() {
        String::new()
    } else {
        format!(
            " because not every test that uses {} is known",
            list(unknown)
        )
    };
    let name = framework_name(framework);
    let reason = format!(
        "{name} source impact for {} could not be determined{cause}; falling back to discovered {name} tests",
        list(triggers.keys().collect()),
    );
    Some((reason, native_candidates.into_values().collect()))
}

/// The changes that need the fallback, each with the files behind it whose users
/// are not all known.
pub(super) fn untraced_native_changes(
    scope: NativeFallbackScope<'_>,
    [changed, deleted]: [&[PathBuf]; 2],
    selected_map: &BTreeMap<PathBuf, SelectedTest>,
    extra_traced_changed_files: &HashSet<String>,
) -> BTreeMap<PathBuf, BTreeSet<PathBuf>> {
    let NativeFallbackScope {
        framework,
        root,
        config,
        discovered,
        unknown_users,
        ..
    } = scope;
    if !super::native_fallback_lang::is_native_framework(framework) {
        return BTreeMap::new();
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

    let mut triggers = BTreeMap::new();
    for changed in changed.iter().chain(deleted) {
        let rel = slash_path(&relative_path(root, changed));
        if !discovered.support.contains(changed)
            && !is_native_source_or_project_change(framework, root, config, &rel)
            && !(deleted.contains(changed) && is_python_helper_name(framework, config, &rel))
        {
            continue;
        }
        let unknown = unknown_users.map_or_else(BTreeSet::new, |users| users.reached_by(changed));
        if !unknown.is_empty() || !traced_changed_files.contains(&rel) {
            triggers.insert(changed.clone(), unknown);
        }
    }
    triggers
}

mod scope;
mod targets;
mod unknown_users;
use scope::is_native_source_or_project_change;
pub(super) use scope::native_fallback_tests;
use targets::{dotnet_fallback_tests, swift_manifest_fallback_tests, tests_with_target_configs};
pub(super) use unknown_users::UnknownUsers;

pub(super) fn slash_path(path: &str) -> String {
    no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(path))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod targets_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
