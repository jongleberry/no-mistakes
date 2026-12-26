use super::environment::framework_name;
use super::relative_path;
use crate::tests::configured_plan_candidates::{
    group_candidates, merge_selected, selected_from_paths, CandidateContext,
};
use crate::tests::{SelectedTest, TestFramework, Warning};
use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::codebase::test_discovery::DiscoveredTests;
use no_mistakes::config::v2::schema::{NoMistakesConfig, TestPlanGroupType};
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
    pub(super) dotnet_facts: Option<&'a no_mistakes::codebase::dotnet::DotnetFactMap>,
    pub(super) allow_full_suite_fallback: bool,
    pub(super) unknown_users: Option<UnknownUsers<'a>>,
    pub(super) graph: Option<&'a DepGraph>,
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
    let framework = scope.framework;
    let root = scope.root;
    let mut triggers = go_programs::changes_without_outside_test(scope, changed_files);
    for (untraced, unknown) in untraced_native_changes(
        scope,
        [changed_files, deleted_files],
        selected_map,
        extra_traced_changed_files,
    ) {
        triggers.entry(untraced).or_default().extend(unknown);
    }
    if triggers.is_empty() {
        return None;
    }

    let scoped_deletion = dotnet::add_deleted_owners(scope, deleted_files, &mut triggers);
    let mut native_candidates: BTreeMap<String, SelectedTest> = BTreeMap::new();
    let mut module_tests = ModuleTests::new(scope, |file| scoped_tests(scope, file, owners));
    for (trigger_file, extra) in &triggers {
        let fallback_tests = module_tests.of(trigger_file, extra);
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
    let full_suite = module_tests.full_suite;
    owners.full_suite |= full_suite;
    if native_candidates.is_empty() {
        return None;
    }

    let trigger_list = triggers
        .keys()
        .map(|trigger| format!("`{}`", relative_path(root, trigger)))
        .collect::<Vec<_>>()
        .join(", ");
    let cause = if scoped_deletion {
        " because deleted Compile items have uncertain ownership, using containing projects and their dependents".to_owned()
    } else if framework == TestFramework::Go {
        go_programs::cause(root, &triggers)
    } else {
        unknown_users::cause(root, &triggers)
    };
    let name = framework_name(framework);
    let reason = format!(
        "{name} source impact for {trigger_list} could not be determined{cause}; falling back to discovered {name} tests",
    );
    Some((reason, native_candidates.into_values().collect()))
}

/// The changes that need the fallback, each with the files behind it whose users
/// are not all known.
pub(super) fn untraced_native_changes(
    scope: NativeFallbackScope<'_>,
    changed_and_deleted: [&[PathBuf]; 2],
    selected_map: &BTreeMap<PathBuf, SelectedTest>,
    extra_traced_changed_files: &HashSet<String>,
) -> BTreeMap<PathBuf, BTreeSet<PathBuf>> {
    let framework = scope.framework;
    let root = scope.root;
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
    let supplemental_only = unknown_users::supplemental_only(scope);
    let mut triggers = BTreeMap::new();
    let [modified, deleted] = changed_and_deleted;
    let modified = modified.iter().map(|p| (p, false));
    for (changed, removed) in modified.chain(deleted.iter().map(|p| (p, true))) {
        let rel = slash_path(&relative_path(root, changed));
        // A deleted test helper is no longer present in discovery's support set.
        let removed_cs = removed && framework == TestFramework::Dotnet && rel.ends_with(".cs");
        if !removed_cs
            && !scope.discovered.support.contains(changed)
            && !is_native_source_or_project_change(framework, root, scope.config, &rel)
        {
            continue;
        }
        let unknown = scope
            .unknown_users
            .map_or_else(BTreeSet::new, |u| u.reached_by(changed));
        if !unknown.is_empty() || !traced_changed_files.contains(&rel) || supplemental_only(changed)
        {
            triggers.insert(changed.clone(), unknown);
        }
    }
    triggers
}

mod by_module;
mod go_programs;
mod scope;
mod targets;
mod unknown_users;
use by_module::ModuleTests;
use scope::{is_native_source_or_project_change, scoped_tests};
use targets::{dotnet_fallback_tests, swift_manifest_fallback_tests, tests_with_target_configs};
pub(super) use unknown_users::UnknownUsers;

pub(super) fn slash_path(path: &str) -> String {
    no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(path))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod targets_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
