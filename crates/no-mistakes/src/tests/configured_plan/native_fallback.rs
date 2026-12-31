use super::environment::framework_name;
use super::relative_path;
use crate::tests::configured_plan_candidates::{
    group_candidates, merge_selected, selected_from_paths, CandidateContext,
};
use crate::tests::{SelectedTest, TestFramework, Warning};
use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::codebase::lang_frontends::GoModuleBoundaries;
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
pub(super) use path::{normalize_config_path, slash_path};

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
    pub(super) sources: &'a no_mistakes::codebase::ts_source::SourceStore,
    pub(super) go_module_boundaries: Option<&'a GoModuleBoundaries>,
    pub(super) revisions: Option<&'a crate::tests::prepared_plan::revisions::RevisionSources>,
    pub(super) diff_files: &'a [crate::tests::diff_parser::DiffFile],
    pub(super) links: Option<&'a no_mistakes::codebase::dependencies::graph::LinkedInputs>,
}

pub(super) struct NativeFallbackSelectionInputs<'a> {
    pub(super) warning_files: crate::tests::WarningFiles,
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

pub(super) struct NativeFallbackResult {
    pub(super) fallback: Option<(String, Vec<SelectedTest>)>,
    pub(super) warnings: Vec<Warning>,
}

pub(super) fn native_fallback_selection(
    inputs: NativeFallbackSelectionInputs<'_>,
) -> NativeFallbackResult {
    let NativeFallbackSelectionInputs {
        scope,
        warning_files,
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
    let untraced = untraced_native_changes(
        scope,
        [changed_files, deleted_files],
        selected_map,
        extra_traced_changed_files,
    );
    let warnings = scope::untraced_deleted_warnings(framework, root, &untraced, deleted_files);
    if scope.all_tests.is_empty() {
        return NativeFallbackResult {
            fallback: None,
            warnings,
        };
    }
    let mut triggers = go_programs::changes_without_outside_test(scope, changed_files);
    if framework == TestFramework::Rails {
        for file in changed_files.iter().chain(deleted_files) {
            if rails::render_input(scope, file) {
                triggers.entry(file.clone()).or_default();
            }
        }
    }
    for (path, unknown) in untraced {
        triggers.entry(path).or_default().extend(unknown);
    }
    if triggers.is_empty() {
        return NativeFallbackResult {
            fallback: None,
            warnings,
        };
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
            // Let append_native_fallback_picks merge stronger module evidence
            // into possible callers without counting the test a second time.
            if used.contains(&candidate.test_file)
                && !(framework == TestFramework::Kotlin
                    && selected_map
                        .get(&no_mistakes::config::resolve(
                            root,
                            Path::new(&candidate.test_file),
                        ))
                        .is_some_and(|test| test.confidence < candidate.confidence))
            {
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
        return NativeFallbackResult {
            fallback: None,
            warnings,
        };
    }
    let trigger_list = warning_files.paths(root, triggers.keys());
    let cause = if scoped_deletion {
        " because deleted Compile items have uncertain ownership, using containing projects and their dependents".to_owned()
    } else if framework == TestFramework::Go {
        go_programs::cause(root, &triggers, warning_files)
    } else {
        unknown_users::cause(root, &triggers, warning_files)
    };
    let name = framework_name(framework);
    let reason = format!(
        "{name} source impact for {trigger_list} could not be determined{cause}; falling back to discovered {name} tests",
    );
    NativeFallbackResult {
        fallback: Some((reason, native_candidates.into_values().collect())),
        warnings,
    }
}

mod by_module;
mod go_programs;
mod rails;
mod scope;
mod targets;
mod unknown_users;
use by_module::ModuleTests;
#[cfg(test)]
use scope::is_native_source_or_project_change;
use scope::scoped_tests;
pub(super) use scope::untraced_deleted_file_warning;
use scope::untraced_native_changes;
pub(in crate::tests) use scope::UNTRACED_DELETED_FILE_WARNING;
use targets::{dotnet_fallback_tests, swift_manifest_fallback_tests, tests_with_target_configs};
pub(super) use unknown_users::UnknownUsers;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod deleted_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod targets_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
