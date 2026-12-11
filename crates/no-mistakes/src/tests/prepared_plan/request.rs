use super::*;
use crate::tests::{PlanInventory, Warning};
use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::codebase::test_discovery::TestRunner;
use std::path::Path;
use std::sync::atomic::Ordering;

impl PreparedTestPlanRequest {
    pub(crate) fn prepare(args: &PlanArgs) -> Result<Self> {
        PreparedTestPlanInputs::prepare(args)?.finish()
    }

    pub(crate) fn args(&self) -> &PlanArgs {
        &self.args
    }

    pub(crate) fn dotnet_facts(&self) -> Option<&no_mistakes::codebase::dotnet::DotnetFactMap> {
        self.prepared_test_projects.dotnet_facts()
    }

    pub(crate) fn root_visible_paths(&self) -> &[PathBuf] {
        &self.root_visible_paths
    }

    pub(crate) fn changed_file_inventory(&self) -> Vec<String> {
        let mut files: Vec<String> = self
            .collected
            .inventory_files
            .iter()
            .map(|path| no_mistakes::codebase::ts_source::relative_slash_path(&self.root, path))
            .collect();
        files.sort();
        files.dedup();
        files
    }

    pub(crate) fn config_path(&self) -> Option<&Path> {
        self.config_path.as_deref()
    }

    pub(crate) fn plan_inventory(&self) -> PlanInventory {
        if let Some(Ok(prepared)) = self.graph.get() {
            return prepared.inventory.clone();
        }
        self.seed_inventory.inventory.clone()
    }

    pub(crate) fn inventory_warnings(&self) -> &[Warning] {
        &self.seed_inventory.warnings
    }

    pub(crate) fn graph(&self) -> Result<&DepGraph> {
        self.prepared_graph().map(|prepared| &prepared.graph)
    }

    pub(in crate::tests) fn graph_with_json_assets(
        &self,
    ) -> Result<(&DepGraph, &JsonAssetSelection)> {
        self.prepared_graph()
            .map(|prepared| (&prepared.graph, &prepared.json_assets))
    }

    pub(crate) fn server_route_closures(
        &self,
    ) -> Option<&crate::fx::FxHashMap<String, crate::fx::PathSet>> {
        self.graph
            .get()
            .and_then(|prepared| prepared.as_ref().ok())
            .map(|prepared| &prepared.server_route_closures)
    }

    fn prepared_graph(&self) -> Result<&closure::PreparedGraph> {
        self.graph
            .get_or_init(|| {
                self.graph_builds.fetch_add(1, Ordering::Relaxed);
                closure::build_prepared_graph(self)
            })
            .as_ref()
            .map_err(|error| anyhow::Error::msg(error.clone()))
    }

    pub(crate) fn graph_is_initialized(&self) -> bool {
        self.graph.get().is_some()
    }

    pub(crate) fn deleted_import_dependents(&self, deleted: &Path) -> Result<Vec<PathBuf>> {
        let prepared = self.prepared_graph()?;
        let target = no_mistakes::codebase::ts_resolver::normalize_path(deleted);
        let session = no_mistakes::codebase::analysis_session::AnalysisSession::new(None);
        let resolver = no_mistakes::codebase::ts_resolver::ScopedImportResolver::new_in_session(
            &self.tsconfig_catalog,
            &prepared.graph_files,
            session.as_ref(),
        );
        let mut importers = std::collections::BTreeSet::new();
        for (importer, specifier) in prepared.graph.unresolved_imports() {
            if resolver
                .resolution_candidates(specifier, importer)
                .contains(&target)
            {
                importers.insert(importer.to_path_buf());
            }
        }
        Ok(importers.into_iter().collect())
    }

    pub(crate) fn graph_build_count(&self) -> usize {
        self.graph_builds.load(Ordering::Relaxed)
    }

    pub(crate) fn playwright_projects(
        &self,
    ) -> Option<&[no_mistakes::integration_tests::types::ConfigProject]> {
        self.prepared_test_projects
            .prepared_projects(TestRunner::Playwright)
    }

    /// Parsed Vitest project metadata from the request's single runner-config
    /// pass. Callers use this for conservative setup diagnostics and must not
    /// reparse configuration when Vitest was not requested.
    pub(crate) fn vitest_projects(
        &self,
    ) -> Option<&[no_mistakes::integration_tests::types::ConfigProject]> {
        self.prepared_test_projects
            .prepared_projects(TestRunner::Vitest)
    }
}
