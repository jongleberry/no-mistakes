mod jest_mapper;
mod manual_warnings;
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

pub struct ConfiguredPlanInputs<'a> {
    pub args: &'a PlanArgs,
    pub framework: TestFramework,
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub changed_files: &'a [PathBuf],
    pub deleted_files: &'a [PathBuf],
    pub diff_files: &'a [DiffFile],
    pub lockfile_changed_packages: &'a [crate::tests::prepared_plan::LockfileChangedPackage],
    pub workspace_map: &'a WorkspaceMap,
    pub forced_fallback: Option<(String, PathBuf)>,
    pub discovered_tests: &'a DiscoveredTests,
    pub prepared: &'a super::prepared_plan::PreparedTestPlanRequest,
    pub timing: Option<&'a mut crate::tests::timing::TimingTracker>,
}

mod cargo_plan;
mod cargo_plan_classify;
mod cargo_plan_entries;
mod cargo_plan_targets;
mod coverage_support;
pub mod dep_triggers;
mod direct_test_owner;
mod discovery;
mod dotnet_owners;
pub mod environment;
mod fallback;
pub mod finalize;
mod graph;
pub mod group_selection;
mod group_selection_types;
mod hints;
mod hints_domains;
pub mod lockfile_seeds;
mod native_fallback;
mod native_fallback_lang;
mod native_semantic_fallback;
pub mod native_semantic_seeds;
mod possible_consumers;
mod project_consumers;
pub use project_consumers::ProjectConsumers;
mod project_candidates;
mod project_traversal;
pub use possible_consumers::{setup_consumers, storage_consumers};
pub mod runner_config;
mod setup_projects;
pub(super) use setup_projects::candidates as project_dependents;
mod storage_state;
mod targeted_triggers;
pub mod vitest_setup_fallback;
pub(super) use vitest_setup_fallback::scope::extensions::is_module as is_jest_module;
mod vitest_setup_groups;
use cargo_plan::{cargo_fallback_selection, cargo_upgrade_fallback_targets, CargoFallbackInputs};
pub use cargo_plan_targets::CargoPlanView;
pub use dep_triggers::dependency_triggers;
pub use direct_test_owner::generate_direct_test_owner_plan_with_prepared;
pub use discovery::{
    compile_globset, discover_framework_tests_for_runner_presence,
    discover_framework_tests_from_prepared,
};
pub use environment::framework_name;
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
pub(in crate::tests) use native_fallback::UNTRACED_DELETED_FILE_WARNING;
use native_fallback::{
    native_dependency_candidates, native_fallback_selection, NativeFallbackScope,
    NativeFallbackSelectionInputs, UnknownUsers,
};
use native_semantic_fallback::{native_semantic_fallback_plan, NativeSemanticFallbackInputs};
use native_semantic_seeds::native_semantic_seed_candidates;
use targeted_triggers::{insert_synthesized_dependency_group, targeted_dependency_candidates};
use vitest_setup_groups::{VitestSetupFallback, VitestSetupFallbackInputs, VitestSetupSelection};

include!("configured_plan/generate.rs");
include!("configured_plan/generate_tail.rs");
include!("configured_plan/early_fallback.rs");
