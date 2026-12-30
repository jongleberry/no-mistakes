pub struct SharedTraversalContext {
    session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
    root: PathBuf,
    tsconfig: TsConfig,
    tsconfig_catalog: std::sync::Arc<crate::codebase::ts_resolver::TsConfigCatalog>,
    tsconfig_build_diagnostics: Vec<crate::codebase::ts_resolver::TsConfigDiagnostic>,
    graph_files: graph::GraphFiles,
    ordinary_excluded_files: std::collections::HashSet<PathBuf>,
    ordinary_retained_roots: std::collections::HashSet<PathBuf>,
    dataset: std::sync::Arc<crate::codebase::analysis_dataset::AnalysisDataset>,
    config: crate::config::v2::NoMistakesConfig,
    config_path: Option<PathBuf>,
    prepared_graph: graph::PreparedGraphConfig,
    build_plan: graph::GraphBuildPlan,
    fact_plan: crate::codebase::ts_source::facts::TsFactPlan,
    fact_context: crate::codebase::ts_source::facts::TsFactContext,
    prepared_test_projects: Option<Box<dyn PreparedProjects>>,
    test_filter: crate::codebase::testing_analysis::test_filter::TestFileFilter,
    facts: Option<crate::codebase::ts_source::facts::TsFactMap>,
    graph: Option<std::sync::Arc<graph::DepGraph>>,
    lazy_import_graph: Option<std::sync::Arc<graph::DepGraph>>,
    lazy_seed_diagnostics: Vec<crate::codebase::ts_resolver::TsConfigDiagnostic>,
    bounded_lazy_import_graphs: HashMap<BoundedImportKey, std::sync::Arc<graph::DepGraph>>,
    bounded_seed_diagnostics:
        HashMap<BoundedImportKey, Vec<crate::codebase::ts_resolver::TsConfigDiagnostic>>,
    graph_ambiguities:
        std::sync::OnceLock<Vec<crate::codebase::ts_resolver::TsConfigDiagnostic>>,
    candidate_inventory_applied: bool,
    escape_universe: Option<graph::GraphFiles>,
    graph_cache: std::sync::Arc<SharedBuildCache<EffectiveGraphPlanKey, graph::DepGraph>>,
    symbol_index_cache: SharedBuildCache<GraphFileUniverseKey, graph::SymbolIndex>,
    import_resolution_cache: crate::codebase::ts_resolver::ImportResolutionCache,
    traversal_results: TraversalResultCache,
    pending_lazy_facts: std::sync::Mutex<Option<crate::codebase::ts_source::facts::TsFactMap>>,
    live_lazy_facts:
        dashmap::DashMap<PathBuf, std::sync::Arc<crate::codebase::ts_source::facts::TsFileFacts>>,
    provenance_by_canonical: std::sync::OnceLock<HashMap<PathBuf, PathBuf>>,
    analysis_generation: u64,
    pub graph_builds: usize,
    pub symbol_index_builds: usize,
}

type TraversalResultSlot =
    std::sync::Arc<std::sync::OnceLock<Result<CachedTraversal, std::sync::Arc<str>>>>;
type TraversalResultCache = std::sync::Mutex<HashMap<TraversalCacheKey, TraversalResultSlot>>;

#[derive(PartialEq, Eq, Hash)]
struct TraversalCacheKey {
    generation: u64,
    dependents: bool,
    entrypoints: Vec<(PathBuf, NodeId, Option<String>)>,
    depth: Option<usize>,
    allowed: Vec<EdgeKind>,
    include_symbols: bool,
    import_only: bool,
    /// The runners decide which runner configs a report's diagnostics cover.
    tests: Vec<String>,
    candidate_include: Vec<String>,
    candidate_exclude: Vec<String>,
}

#[derive(Clone)]
struct CachedTraversal {
    entries: Vec<graph::NodeEntry>,
    // Resolver diagnostics are produced while a graph is built and while this
    // traversal records the problems of the files that it read. Keep the
    // request-local snapshot alongside its traversal so a cache hit can render
    // the same report without leaking diagnostics into other traversals.
    runtime_diagnostics: Vec<crate::codebase::ts_resolver::TsConfigDiagnostic>,
    tsconfig_provenance: Vec<crate::codebase::ts_resolver::TsConfigProvenance>,
}

impl SharedTraversalContext {
    pub fn session_arc(
        &self,
    ) -> std::sync::Arc<crate::codebase::analysis_session::AnalysisSession> {
        self.session.clone()
    }

    pub fn workspace(&self) -> &crate::codebase::workspace_resolution::IndexedWorkspaceMap {
        self.prepared_graph.workspace()
    }

    /// Share canonical graph construction only after the sibling projections
    /// are proven to resolve every indexable importer identically. A graph with
    /// `extends` edges also reads the ambient modules of each file's owning
    /// config, so two scopes that both build one must agree on ownership too.
    /// Other plans never read ambient modules and keep sharing one graph.
    pub fn share_graph_cache_if_equivalent(&mut self, other: &Self) {
        if self.root == other.root
            && self
                .graph_files
                .same_universe_content(&other.graph_files)
            && self.tsconfig_catalog.resolution_projection_equivalent(
                &other.tsconfig_catalog,
                self.graph_files.indexable(),
            )
            && (!(self.build_plan.extends && other.build_plan.extends)
                || self
                    .tsconfig_catalog
                    .ownership_equivalent(&other.tsconfig_catalog, self.graph_files.indexable()))
        {
            self.graph_files.share_universe_identity_from(&other.graph_files);
            self.graph_cache = std::sync::Arc::clone(&other.graph_cache);
        }
    }

    #[doc(hidden)]
    pub fn graph_cache_identity(&self) -> usize {
        std::sync::Arc::as_ptr(&self.graph_cache) as usize
    }
}

include!("shared_traversal/accessors.rs");

#[cfg(test)]
#[path = "shared_traversal/test_support.rs"]
mod test_support;
