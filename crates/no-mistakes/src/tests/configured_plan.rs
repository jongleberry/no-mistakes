use super::configured_plan_candidates::CandidateContext;
use super::diff_parser::DiffFile;
use super::plan::relative_path;
use super::{
    push_resource_diagnostics, push_unique_warnings, untraceable_package_dependency_warning,
    warning_key, PlanArgs, SelectedTest, TestFramework, TestPlan, TestPlanGroupResult, Warning,
    WarningKey,
};
use crate::playwright::coverage_warnings as playwright_coverage_warnings;
use anyhow::Result;
use no_mistakes::codebase::test_discovery::DiscoveredTests;
use no_mistakes::codebase::workspaces::WorkspaceMap;
use no_mistakes::config::v2::schema::NoMistakesConfig;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(crate) struct ConfiguredPlanInputs<'a> {
    pub(crate) args: &'a PlanArgs,
    pub(crate) framework: TestFramework,
    pub(crate) root: &'a Path,
    pub(crate) config: &'a NoMistakesConfig,
    pub(crate) changed_files: &'a [PathBuf],
    pub(crate) deleted_files: &'a [PathBuf],
    pub(crate) diff_files: &'a [DiffFile],
    pub(crate) lockfile_changed_packages:
        &'a [crate::tests::prepared_plan::LockfileChangedPackage],
    pub(crate) workspace_map: &'a WorkspaceMap,
    pub(crate) forced_fallback: Option<(String, PathBuf)>,
    pub(crate) discovered_tests: &'a DiscoveredTests,
    pub(crate) prepared: &'a super::prepared_plan::PreparedTestPlanRequest,
    pub(crate) timing: Option<&'a mut crate::impacted_checks::timing::TimingTracker>,
}

mod cargo_plan;
mod cargo_plan_classify;
mod cargo_plan_entries;
mod cargo_plan_targets;
mod coverage_support;
pub(super) mod dep_triggers;
mod direct_test_owner;
mod discovery;
mod dotnet_owners;
pub(crate) mod environment;
mod fallback;
mod finalize;
mod graph;
mod group_selection;
mod group_selection_types;
mod hints;
mod hints_domains;
pub(crate) mod lockfile_seeds;
mod native_fallback;
mod native_fallback_lang;
mod native_semantic_fallback;
pub(crate) mod native_semantic_seeds;
mod project_candidates;
mod setup_projects;
mod storage_state;
mod targeted_triggers;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
pub(super) mod vitest_setup_fallback;
mod vitest_setup_groups;
use cargo_plan::{cargo_fallback_selection, cargo_upgrade_fallback_targets, CargoFallbackInputs};
pub(super) use cargo_plan_targets::CargoPlanView;
use dep_triggers::dependency_triggers;
pub(crate) use direct_test_owner::generate_direct_test_owner_plan_with_prepared;
pub(crate) use discovery::{compile_globset, discover_framework_tests_from_prepared};
pub(super) use environment::framework_name;
use environment::{
    configured_environment, configured_groups, effective_global_config_fallback, limit_count,
    override_limit,
};
use fallback::{fallback_plan, FallbackRequest};
use finalize::{
    append_native_fallback_picks, attach_targets, sorted_selected_tests, sorted_warnings,
};
use group_selection::select_configured_groups;
use group_selection_types::GroupSelectionInputs;
use hints::build_coverage_hints_from_prepared;
use lockfile_seeds::{
    apply_lockfile_seeds, lockfile_seed_candidates, LockfileSeedApplication, LockfileSeedSelection,
};
use native_fallback::{
    native_dependency_candidates, native_fallback_selection, NativeFallbackScope,
    NativeFallbackSelectionInputs,
};
use native_semantic_fallback::{native_semantic_fallback_plan, NativeSemanticFallbackInputs};
use native_semantic_seeds::native_semantic_seed_candidates;
use targeted_triggers::{insert_synthesized_dependency_group, targeted_dependency_candidates};
use vitest_setup_groups::{VitestSetupFallback, VitestSetupFallbackInputs, VitestSetupSelection};

include!("configured_plan/generate.rs");
include!("configured_plan/generate_tail.rs");
include!("configured_plan/early_fallback.rs");

fn python_fixture_warnings(
    framework: TestFramework,
    root: &Path,
    sources: &no_mistakes::codebase::ts_source::SourceStore,
) -> Vec<Warning> {
    if framework != TestFramework::Python {
        return Vec::new();
    }
    sources
        .python_fixture_errors()
        .into_iter()
        .map(|(path, error)| Warning {
            r#type: "python-fixture-unanalyzable".to_owned(),
            file: relative_path(root, &path),
            message: format!("Could not analyze pytest fixtures: {error}"),
            line: None,
        })
        .collect()
}
