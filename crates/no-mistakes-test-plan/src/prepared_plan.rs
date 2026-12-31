pub(crate) mod revisions;

#[doc(hidden)]
#[derive(Clone, Debug)]
pub enum ResolutionChange {
    None,
    Named,
    Directory(PathBuf),
}
#[derive(Clone, Debug)]
pub struct LockfileChangedPackage {
    pub package_name: String,
    pub lockfile_rel: String,
    #[doc(hidden)]
    pub manifest_scope: Vec<PathBuf>,
    #[doc(hidden)]
    pub resolution_change: ResolutionChange,
    pub warn_if_untraceable: bool,
}

pub fn javascript_dependency_framework(framework: Option<TestFramework>) -> bool {
    matches!(
        framework,
        None | Some(
            TestFramework::Vitest
                | TestFramework::Playwright
                | TestFramework::Jest
                | TestFramework::Bun
                | TestFramework::Node
        )
    )
}
use crate::changed_files::ChangedFiles;
use crate::dotnet_dependency_changes::DotnetDependencyAnalysis;
use crate::json_assets::{JsonAssetChanges, JsonAssetSelection};
use crate::lockfile_changes::LockfileAnalysis;
use crate::package_manifest_changes::PackageManifestAnalysis;
use crate::swift_manifest_changes::SwiftManifestAnalysis;
use crate::swift_resolved_changes::SwiftResolvedAnalysis;
use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::{GraphBuildPlan, PreparedGraphConfig};
use no_mistakes_core::codebase::test_discovery::{DiscoveredTests, TestRunner};
use no_mistakes_core::codebase::ts_resolver::TsConfig;
use no_mistakes_core::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use no_mistakes_core::codebase::workspaces::WorkspaceMap;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::tests::{PlanArgs, TestFramework};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{atomic::AtomicUsize, Arc, Mutex, OnceLock};
mod closure;
mod closure_edges;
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
mod runner_discovery;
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
pub use tsconfig_warnings::script_graph_warnings;
#[cfg(any(test, feature = "test-support"))]
pub use tsconfig_warnings::{is_compiler_config_name, is_compiler_config_source};
mod workspace_vitest;
mod xcode_filters;
pub use helpers::test_runner;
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

pub(in crate::prepared_plan) struct GraphInputs {
    pub(super) tsconfig_catalog: Arc<no_mistakes_core::codebase::ts_resolver::TsConfigCatalog>,
    pub(super) discovery_files: Vec<PathBuf>,
    pub(super) excluded_configs: HashSet<PathBuf>,
    pub(super) resource_candidates: Vec<PathBuf>,
    pub(super) seed_inventory: scope::SeedInventory,
    pub(super) graph_plan: GraphBuildPlan,
    pub(super) prepared_graph_config: PreparedGraphConfig,
    pub(super) prepared_test_projects:
        Arc<no_mistakes_core::codebase::test_discovery::PreparedTestProjects>,
    pub(super) test_filter: no_mistakes_core::codebase::test_filter::TestFileFilter,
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
pub struct PreparedTestPlanInputs {
    graph_plan: GraphBuildPlan,
    args: PlanArgs,
    pub root: PathBuf,
    pub visible_paths: Arc<VisiblePathSnapshot>,
    root_visible_paths: Arc<Vec<PathBuf>>,
    pub config: NoMistakesConfig,
    config_path: Option<PathBuf>,
    pub collected: ChangedFiles,
    changes_input: Option<super::plan::changes::ChangesInput>,
}

pub struct PreparedTestPlanRequest {
    pub output: super::plan::threshold::PlanOutput,
    args: PlanArgs,
    pub root: PathBuf,
    pub visible_paths: Arc<VisiblePathSnapshot>,
    sources: Arc<SourceStore>,
    revisions: revisions::RevisionSources,
    root_visible_paths: Arc<Vec<PathBuf>>,
    pub config: NoMistakesConfig,
    config_path: Option<PathBuf>,
    pub(crate) tsconfig: TsConfig,
    pub tsconfig_catalog: Arc<no_mistakes_core::codebase::ts_resolver::TsConfigCatalog>,
    pub collected: ChangedFiles,
    pub changed_files: Vec<PathBuf>,
    linked_targets: linked_targets::LinkedTargets,
    json_assets: JsonAssetChanges,
    pub package_manifest_analysis: PackageManifestAnalysis,
    pub lockfile_analysis: LockfileAnalysis,
    pub swift_resolved_analysis: SwiftResolvedAnalysis,
    pub swift_manifest_analysis: SwiftManifestAnalysis,
    pub dotnet_dependency_analysis: DotnetDependencyAnalysis,
    pub lockfile_changed_packages: Vec<LockfileChangedPackage>,
    pub workspace_map: WorkspaceMap,
    discovery_files: Vec<PathBuf>,
    excluded_configs: HashSet<PathBuf>,
    resource_candidates: Vec<PathBuf>,
    seed_inventory: scope::SeedInventory,
    graph_plan: GraphBuildPlan,
    prepared_graph_config: PreparedGraphConfig,
    pub(super) prepared_test_projects:
        Arc<no_mistakes_core::codebase::test_discovery::PreparedTestProjects>,
    ignored_test_projects:
        OnceLock<no_mistakes_core::codebase::test_discovery::PreparedTestProjects>,
    test_filter: no_mistakes_core::codebase::test_filter::TestFileFilter,
    graph: OnceLock<std::result::Result<closure::PreparedGraph, String>>,
    discovered_tests: Mutex<HashMap<TestFramework, std::result::Result<DiscoveredTests, String>>>,
    changes_input: Option<super::plan::changes::ChangesInput>,
    config_invalidation: OnceLock<
        std::result::Result<Option<crate::config_invalidation::ConfigInvalidation>, String>,
    >,
    #[cfg(any(test, feature = "test-support"))]
    pub cargo_view_builds: AtomicUsize,
    graph_builds: AtomicUsize,
    framework_discoveries: AtomicUsize,
}

impl PreparedTestPlanRequest {
    pub fn prepared_graph_config(&self) -> &PreparedGraphConfig {
        &self.prepared_graph_config
    }

    pub fn package_changes(&self) -> std::borrow::Cow<'_, [LockfileChangedPackage]> {
        self.package_manifest_analysis
            .with_resolution_seeds(&self.lockfile_changed_packages)
    }

    pub fn framework_packages(
        &self,
        framework: TestFramework,
    ) -> std::borrow::Cow<'_, [LockfileChangedPackage]> {
        let packages = self.package_changes();
        let accepts = |change: &LockfileChangedPackage| {
            crate::lockfile_changes::applies(&change.lockfile_rel, Some(framework))
        };
        if packages.iter().all(accepts) {
            packages
        } else {
            std::borrow::Cow::Owned(packages.iter().filter(|p| accepts(p)).cloned().collect())
        }
    }
}

#[path = "prepared_plan_discovery.rs"]
mod prepared_plan_discovery;

#[cfg(test)]
#[path = "prepared_plan/tests.rs"]
mod tests;
