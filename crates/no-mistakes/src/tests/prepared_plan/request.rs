use super::*;
use crate::tests::{PlanInventory, Warning};
use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::codebase::test_discovery::TestRunner;
use no_mistakes::codebase::ts_resolver::{normalize_path, ScopedImportResolver};
use std::collections::{BTreeMap, BTreeSet};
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
                let mut prepared = closure::build_prepared_graph(self)?;
                if self.graph_plan.vitest_barrel_runtime {
                    self.retain_removed_initializers(&mut prepared);
                }
                Ok(prepared)
            })
            .as_ref()
            .map_err(|error| anyhow::Error::msg(error.clone()))
    }

    fn retain_removed_initializers(&self, prepared: &mut closure::PreparedGraph) {
        use crate::codebase::dependencies::extract::is_indexable;
        use crate::codebase::ts_source::facts::TsFileFacts;
        use crate::tests::config_invalidation::apply_unified_hunks;

        // A path-only request has the current checkout as its sole input. With
        // a patch, only narrow when the previous body can also be proven inert.
        for patch in &self.collected.diff_files {
            let path = &patch.path;
            if patch.removed_lines.is_empty()
                || !is_indexable(path)
                || !prepared.graph_files.contains_visible(path)
            {
                continue;
            }
            let previous = self.sources.read_path(path).ok().and_then(|source| {
                apply_unified_hunks(&source.replace("\r\n", "\n"), patch, true).ok()
            });
            if !previous.is_some_and(|source| TsFileFacts::inert_revision(path, &source)) {
                prepared.graph.retain_previous_initialization(path);
            }
        }
    }

    pub(crate) fn graph_is_initialized(&self) -> bool {
        self.graph.get().is_some()
    }

    pub(crate) fn deleted_import_dependents(
        &self,
        deleted: impl IntoIterator<Item = PathBuf>,
    ) -> Result<BTreeMap<PathBuf, BTreeSet<PathBuf>>> {
        let prepared = self.prepared_graph()?;
        let deleted: BTreeSet<_> = deleted
            .into_iter()
            .map(|path| normalize_path(&path))
            .collect();
        let resolver =
            ScopedImportResolver::from_visible(&self.tsconfig_catalog, &prepared.graph_files);
        let mut importers: BTreeMap<PathBuf, BTreeSet<PathBuf>> = BTreeMap::new();
        for (importer, imports) in prepared.graph.local_import_resolutions() {
            resolver.visit_candidates_before_targets(
                importer,
                imports,
                self.prepared_graph_config.workspace(),
                &prepared.graph_files,
                |candidate| {
                    if deleted.contains(candidate) {
                        importers
                            .entry(candidate.to_path_buf())
                            .or_default()
                            .insert(importer.to_path_buf());
                    }
                },
            );
        }
        Ok(importers)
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
