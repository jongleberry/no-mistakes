#[doc(hidden)]
pub mod cargo_plan;
#[doc(hidden)]
pub mod cargo_plan_classify;
#[doc(hidden)]
pub mod cargo_plan_entries;
#[doc(hidden)]
pub mod cargo_plan_targets;
#[doc(hidden)]
pub mod dotnet_owners;
#[doc(hidden)]
pub mod fallback;
pub mod lockfile_seeds;
#[doc(hidden)]
pub mod native_fallback;
#[doc(hidden)]
pub mod native_fallback_lang;
#[doc(hidden)]
pub mod possible_consumers;
#[doc(hidden)]
pub mod project_candidates;
#[doc(hidden)]
pub mod project_consumers;
#[doc(hidden)]
pub mod project_traversal;
#[doc(hidden)]
pub mod setup_projects;
pub(crate) mod vitest_alias_fallback;
pub mod vitest_setup_fallback;
#[doc(hidden)]
pub mod vitest_setup_groups;

pub use cargo_plan::{
    cargo_fallback_selection, cargo_upgrade_fallback_targets, CargoFallbackInputs,
};
pub use cargo_plan_targets::CargoPlanView;
use fallback::{fallback_plan, FallbackRequest};
use lockfile_seeds::{
    apply_lockfile_seeds, lockfile_seed_candidates, LockfileSeedApplication, LockfileSeedSelection,
};
use native_fallback::{
    native_dependency_candidates, native_fallback_selection, NativeFallbackScope,
    NativeFallbackSelectionInputs, UnknownUsers,
};
pub use possible_consumers::{setup_consumers, storage_consumers};
pub use project_consumers::ProjectConsumers;
pub use setup_projects::candidates as project_dependents;
use vitest_setup_groups::{VitestSetupFallback, VitestSetupFallbackInputs, VitestSetupSelection};
mod jest_mapper;
mod manual_warnings;
use crate::configured_plan_candidates::CandidateContext;
use crate::diff_parser::DiffFile;
use crate::prepared_plan::{LockfileChangedPackage, PreparedTestPlanRequest};
use anyhow::Result;
use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use no_mistakes_core::codebase::workspaces::WorkspaceMap;
use no_mistakes_core::config::v2::schema::NoMistakesConfig;
use no_mistakes_core::playwright::coverage_warnings as playwright_coverage_warnings;
use no_mistakes_core::tests::plan::relative_path;
use no_mistakes_core::tests::{
    push_resource_diagnostics_for_framework, push_unique_warnings,
    untraceable_package_dependency_warning, warning_key, PlanArgs, SelectedTest, TestFramework,
    TestPlan, TestPlanGroupResult, Warning, WarningKey,
};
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
    pub lockfile_changed_packages: &'a [LockfileChangedPackage],
    pub workspace_map: &'a WorkspaceMap,
    pub forced_fallback: Option<(String, PathBuf)>,
    pub discovered_tests: &'a DiscoveredTests,
    pub prepared: &'a PreparedTestPlanRequest,
    pub timing: Option<&'a mut crate::timing::TimingTracker>,
}

pub(crate) mod cargo_docs;
mod coverage_support;
pub mod dep_triggers;
mod direct_test_owner;
mod discovery;
pub mod environment;
pub mod finalize;
mod graph;
pub mod group_selection;
mod group_selection_types;
mod hints;
mod hints_domains;
mod native_semantic_fallback;
pub mod native_semantic_seeds;
mod project_entry;
pub mod runner_config;
mod storage_state;
mod targeted_triggers;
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
use finalize::{
    append_native_fallback_picks, attach_targets, sorted_selected_tests, sorted_warnings,
};
use group_selection::select_configured_groups;
use group_selection_types::GroupSelectionInputs;
use hints::build_coverage_hints_from_prepared;
use native_semantic_fallback::{native_semantic_fallback_plan, NativeSemanticFallbackInputs};
use native_semantic_seeds::native_semantic_seed_candidates;
pub use no_mistakes_core::tests::plan_config::UNTRACED_DELETED_FILE_WARNING;
use targeted_triggers::{insert_synthesized_dependency_group, targeted_dependency_candidates};

include!("configured_plan/generate.rs");
include!("configured_plan/generate_tail.rs");
include!("configured_plan/early_fallback.rs");
