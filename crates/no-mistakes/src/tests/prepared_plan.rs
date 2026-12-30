use super::changed_files::ChangedFiles;
use super::dotnet_dependency_changes::DotnetDependencyAnalysis;
use super::json_assets::{JsonAssetChanges, JsonAssetSelection};
use super::lockfile_changes::LockfileAnalysis;
use super::package_manifest_changes::PackageManifestAnalysis;
use super::swift_manifest_changes::SwiftManifestAnalysis;
use super::swift_resolved_changes::SwiftResolvedAnalysis;
use super::{PlanArgs, TestFramework};
use anyhow::Result;
use no_mistakes::codebase::dependencies::graph::{GraphBuildPlan, PreparedGraphConfig};
use no_mistakes::codebase::test_discovery::{DiscoveredTests, TestRunner};
use no_mistakes::codebase::ts_resolver::TsConfig;
use no_mistakes::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use no_mistakes::codebase::workspaces::WorkspaceMap;
use no_mistakes::config::v2::NoMistakesConfig;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex, OnceLock};
mod closure;
mod closure_edges;
#[path = "../prepared_plan/closure_facts.rs"]
mod closure_facts;
mod closure_playwright;
mod closure_repo;
mod closure_server;
mod graph_inputs;
mod graph_inputs_finalize;
mod helpers;
mod ignored_runners;
mod inputs;
mod linked_targets;
mod native_filters;
mod plan_inputs_guard;
mod queue_glob_warnings;
mod request;
mod rust_fixture_seeds;
mod scope;
mod scope_frameworks;
mod scope_inputs;
mod scope_playwright;
mod scope_projects;
mod scope_server_routes;
mod scope_test_inventory;
mod skipped;
mod swift_graph_scope;
mod swift_graph_scope_dotnet;
mod tsconfig_warnings;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
pub(in crate::tests) use tsconfig_warnings::{is_compiler_config_name, is_compiler_config_source};
mod xcode_filters;
pub(super) use helpers::test_runner;
pub(crate) mod revisions;

pub(super) fn test_framework(runner: TestRunner) -> TestFramework {
    match runner {
        TestRunner::Dotnet => TestFramework::Dotnet,
        TestRunner::Playwright => TestFramework::Playwright,
        TestRunner::Vitest => TestFramework::Vitest,
        TestRunner::Swift => TestFramework::Swift,
        TestRunner::Python => TestFramework::Python,
        TestRunner::Go => TestFramework::Go,
        TestRunner::Cargo => TestFramework::Cargo,
        TestRunner::Rails => TestFramework::Rails,
        TestRunner::Php => TestFramework::Php,
        TestRunner::Java => TestFramework::Java,
        TestRunner::Kotlin => TestFramework::Kotlin,
        TestRunner::Elixir => TestFramework::Elixir,
        TestRunner::Dart => TestFramework::Dart,
        TestRunner::Bun => TestFramework::Bun,
        TestRunner::Node => TestFramework::Node,
        TestRunner::Jest => TestFramework::Jest,
    }
}

pub(in crate::tests::prepared_plan) struct GraphInputs {
    pub(super) tsconfig_catalog: Arc<no_mistakes::codebase::ts_resolver::TsConfigCatalog>,
    pub(super) discovery_files: Vec<PathBuf>,
    pub(super) excluded_configs: HashSet<PathBuf>,
    pub(super) resource_candidates: Vec<PathBuf>,
    pub(super) seed_inventory: scope::SeedInventory,
    pub(super) graph_plan: GraphBuildPlan,
    pub(super) prepared_graph_config: PreparedGraphConfig,
    pub(super) prepared_test_projects:
        Arc<no_mistakes::codebase::test_discovery::PreparedTestProjects>,
    pub(super) test_filter: no_mistakes::codebase::test_filter::TestFileFilter,
}

pub(super) struct PreparedDependencies {
    pub(super) tsconfig: TsConfig,
    pub(super) sources: Arc<SourceStore>,
    pub(super) revisions: revisions::RevisionSources,
    pub(super) changed_files: Vec<PathBuf>,
    pub(super) json_assets: JsonAssetChanges,
    pub(super) workspace_map: WorkspaceMap,
    pub(super) package_manifest_analysis: PackageManifestAnalysis,
    pub(super) lockfile_analysis: LockfileAnalysis,
    pub(super) swift_resolved_analysis: SwiftResolvedAnalysis,
    pub(super) swift_manifest_analysis: SwiftManifestAnalysis,
    pub(super) dotnet_dependency_analysis: DotnetDependencyAnalysis,
    pub(super) lockfile_changed_packages: Vec<LockfileChangedPackage>,
}

/// Immutable, request-scoped inputs shared by direct test plans and the
/// multi-framework impacted-check fanout.
pub(crate) struct PreparedTestPlanInputs {
    graph_plan: GraphBuildPlan,
    args: PlanArgs,
    pub(crate) root: PathBuf,
    pub(crate) visible_paths: Arc<VisiblePathSnapshot>,
    root_visible_paths: Arc<Vec<PathBuf>>,
    pub(crate) config: NoMistakesConfig,
    config_path: Option<PathBuf>,
    pub(crate) collected: ChangedFiles,
    changes_input: Option<super::plan::changes::ChangesInput>,
}

#[derive(Clone, Debug)]
pub(crate) enum ResolutionChange {
    None,
    Named,
    Directory(PathBuf),
}

#[derive(Clone, Debug)]
pub(crate) struct LockfileChangedPackage {
    pub(crate) package_name: String,
    pub(crate) lockfile_rel: String,
    pub(crate) manifest_scope: Vec<PathBuf>,
    pub(crate) resolution_change: ResolutionChange,
    pub(crate) warn_if_untraceable: bool,
}

pub(crate) struct PreparedTestPlanRequest {
    pub(in crate::tests) output: super::plan::threshold::PlanOutput,
    args: PlanArgs,
    pub(crate) root: PathBuf,
    pub(crate) visible_paths: Arc<VisiblePathSnapshot>,
    sources: Arc<SourceStore>,
    revisions: revisions::RevisionSources,
    root_visible_paths: Arc<Vec<PathBuf>>,
    pub(crate) config: NoMistakesConfig,
    config_path: Option<PathBuf>,
    pub(crate) tsconfig: TsConfig,
    pub(in crate::tests) tsconfig_catalog: Arc<no_mistakes::codebase::ts_resolver::TsConfigCatalog>,
    pub(crate) collected: ChangedFiles,
    pub(crate) changed_files: Vec<PathBuf>,
    linked_targets: linked_targets::LinkedTargets,
    json_assets: JsonAssetChanges,
    pub(crate) package_manifest_analysis: PackageManifestAnalysis,
    pub(crate) lockfile_analysis: LockfileAnalysis,
    pub(crate) swift_resolved_analysis: SwiftResolvedAnalysis,
    pub(crate) swift_manifest_analysis: SwiftManifestAnalysis,
    pub(crate) dotnet_dependency_analysis: DotnetDependencyAnalysis,
    pub(crate) lockfile_changed_packages: Vec<LockfileChangedPackage>,
    pub(crate) workspace_map: WorkspaceMap,
    discovery_files: Vec<PathBuf>,
    excluded_configs: HashSet<PathBuf>,
    resource_candidates: Vec<PathBuf>,
    seed_inventory: scope::SeedInventory,
    graph_plan: GraphBuildPlan,
    prepared_graph_config: PreparedGraphConfig,
    pub(super) prepared_test_projects:
        Arc<no_mistakes::codebase::test_discovery::PreparedTestProjects>,
    ignored_test_projects: OnceLock<no_mistakes::codebase::test_discovery::PreparedTestProjects>,
    test_filter: no_mistakes::codebase::test_filter::TestFileFilter,
    graph: OnceLock<std::result::Result<closure::PreparedGraph, String>>,
    discovered_tests: Mutex<HashMap<TestFramework, std::result::Result<DiscoveredTests, String>>>,
    changes_input: Option<super::plan::changes::ChangesInput>,
    config_invalidation: OnceLock<
        std::result::Result<Option<super::config_invalidation::ConfigInvalidation>, String>,
    >,
    #[cfg(test)]
    pub(super) cargo_view_builds: AtomicUsize,
    graph_builds: AtomicUsize,
    framework_discoveries: AtomicUsize,
}

pub(crate) fn javascript_dependency_framework(framework: Option<TestFramework>) -> bool {
    matches!(
        framework,
        None | Some(TestFramework::Vitest)
            | Some(TestFramework::Playwright)
            | Some(TestFramework::Jest | TestFramework::Bun | TestFramework::Node)
    )
}

impl PreparedTestPlanRequest {
    pub(crate) fn prepared_graph_config(
        &self,
    ) -> &no_mistakes::codebase::dependencies::graph::PreparedGraphConfig {
        &self.prepared_graph_config
    }
}

#[path = "prepared_plan_discovery.rs"]
mod prepared_plan_discovery;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "prepared_plan/tests.rs"]
mod tests;
