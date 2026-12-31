use super::{
    closure, JsonAssetSelection, PlanArgs, PreparedTestPlanInputs, PreparedTestPlanRequest, Result,
};
use crate::tests::{PlanInventory, Warning};
use no_mistakes::codebase::dependencies::graph::{DepGraph, GraphFiles, TsFactLookup};
use no_mistakes::codebase::test_discovery::TestRunner;
use no_mistakes::codebase::ts_resolver::{normalize_path, ScopedImportResolver};
use no_mistakes_ts_analysis::source_access::SourceAccess;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{atomic::Ordering, Arc};

impl PreparedTestPlanRequest {
    pub fn prepare(args: &PlanArgs) -> Result<Self> {
        PreparedTestPlanInputs::prepare(args)?.finish()
    }
    pub fn args(&self) -> &PlanArgs {
        &self.args
    }
    pub fn dotnet_facts(&self) -> Option<&no_mistakes::codebase::dotnet::DotnetFactMap> {
        self.prepared_test_projects.dotnet_facts()
    }

    pub fn is_native_support(&self, path: &Path) -> bool {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("swift") => self
                .swift_facts()
                .and_then(|f| f.files.get(path))
                .is_some_and(|f| f.is_support),
            Some("cs") => self
                .dotnet_facts()
                .and_then(|f| f.files.get(path))
                .is_some_and(|f| f.is_support),
            _ => false,
        }
    }

    pub fn root_visible_paths(&self) -> &[PathBuf] {
        &self.root_visible_paths
    }
    pub fn changed_file_inventory(&self) -> Vec<String> {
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
    pub fn plan_inventory(&self) -> PlanInventory {
        if let Some(Ok(prepared)) = self.graph.get() {
            return prepared.inventory.clone();
        }
        self.seed_inventory.inventory.clone()
    }
    pub fn inventory_warnings(&self) -> &[Warning] {
        &self.seed_inventory.warnings
    }
    pub fn graph(&self) -> Result<&DepGraph> {
        self.prepared_graph().map(|prepared| &prepared.graph)
    }

    pub fn graph_with_json_assets(&self) -> Result<(&DepGraph, &JsonAssetSelection)> {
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
                closure::build_prepared_graph(self).map(|mut prepared| {
                    prepared
                        .graph
                        .set_angular_configuration(self.args.configuration.clone());
                    prepared
                })
            })
            .as_ref()
            .map_err(|error| anyhow::Error::msg(error.clone()))
    }
    pub(super) fn retain_removed_initializers(
        &self,
        graph: &mut DepGraph,
        graph_files: &GraphFiles,
        facts: &dyn TsFactLookup,
    ) {
        use crate::codebase::dependencies::extract::is_indexable;
        use crate::tests::config_invalidation::apply_unified_hunks;

        // A path-only request has the current checkout as its sole input. With
        // a patch, only narrow when the previous body can also be proven inert
        // and loaded the same modules. An added import counts too.
        for patch in &self.collected.diff_files {
            let path = &patch.path;
            if !is_indexable(path) || !graph_files.contains_visible(path) {
                continue;
            }
            // `None` keeps previous initialization edges and selects more tests.
            // ast-grep-ignore: no-discarded-source-read
            let previous = self.sources.read_path(path).ok().and_then(|source| {
                apply_unified_hunks(&source.replace("\r\n", "\n"), patch, true).ok()
            });
            if !previous.is_some_and(|source| {
                facts
                    .get_ts_facts(path)
                    .is_some_and(|current| current.inert_revision(path, &source))
            }) {
                graph.retain_previous_initialization(path);
            }
        }
    }
    pub fn graph_is_initialized(&self) -> bool {
        self.graph.get().is_some()
    }
    pub fn deleted_import_dependents(
        &self,
        deleted: impl IntoIterator<Item = PathBuf>,
    ) -> Result<BTreeMap<PathBuf, BTreeSet<PathBuf>>> {
        let prepared = self.prepared_graph()?;
        let deleted = deleted.into_iter().map(|p| normalize_path(&p)).collect();
        let resolver =
            ScopedImportResolver::from_visible(&self.tsconfig_catalog, &prepared.graph_files)
                .with_sources(Arc::clone(&self.sources) as Arc<dyn SourceAccess>);
        let mut importers = BTreeMap::new();
        prepared
            .graph
            .deleted_jest_importers(&deleted, &mut importers);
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
    pub fn graph_build_count(&self) -> usize {
        self.graph_builds.load(Ordering::Relaxed)
    }
    pub(in crate::tests) fn unresolved_playwright_projects(
        &self,
    ) -> Vec<no_mistakes::codebase::playwright_hooks::UnresolvedPlaywrightProject> {
        use no_mistakes::codebase::playwright_hooks::UnresolvedPlaywrightCause::StorageState;
        let runner = &self.prepared_test_projects.unresolved_playwright_projects;
        if !self.graph_is_initialized() {
            return runner.clone();
        }
        // Only the runner reads storage paths. Graph selection cannot supersede these gaps.
        let mut issues = self.prepared_graph_config.unresolved_projects();
        let storage = runner.iter().filter(|gap| gap.cause == StorageState);
        issues.extend(storage.cloned());
        issues
    }
    pub(in crate::tests) fn vitest_plan_gaps(
        &self,
    ) -> &no_mistakes::integration_tests::runner_config::VitestPlanGaps {
        &self.prepared_test_projects.vitest_plan_gaps
    }
    pub(crate) fn playwright_projects(
        &self,
    ) -> Option<&[no_mistakes::integration_tests::types::ConfigProject]> {
        self.prepared_test_projects
            .prepared_projects(TestRunner::Playwright)
    }
    pub fn setup_projects(
        &self,
        framework: crate::tests::TestFramework,
    ) -> Option<&[no_mistakes::integration_tests::types::ConfigProject]> {
        match framework {
            crate::tests::TestFramework::Playwright => self.playwright_projects(),
            crate::tests::TestFramework::Vitest => self
                .prepared_test_projects
                .prepared_projects(TestRunner::Vitest),
            crate::tests::TestFramework::Jest => self
                .prepared_test_projects
                .prepared_projects(TestRunner::Jest),
            _ => None,
        }
    }
}
