use super::*;
use crate::fx::fx_map;
use std::collections::HashMap;
use std::path::PathBuf;
pub(crate) fn merge_import_target(
    map: &mut ImportTargetMap,
    importer: &Path,
    specifier: impl Into<String>,
    next: impl Into<ImportTargetRecord>,
) {
    merge_import_target_for_kind(map, importer, specifier, ImportKind::Static, next, true);
}

pub(super) fn test_interner() -> PathInterner {
    PathInterner::new()
}

mod edge_maps;
mod graph_files;
mod playwright;

pub(crate) use edge_maps::add_distinct_worker_file_edges;
pub(super) use edge_maps::add_queue_edges;
use edge_maps::edge_index_from_test_maps;
pub(super) use playwright::{collect_playwright_route_edges, run_playwright_selector_analysis};

/// Construct a graph directly from pre-built maps for tests.
pub(crate) fn from_raw_maps(
    root: PathBuf,
    forward: HashMap<PathBuf, Vec<PathBuf>>,
    reverse: HashMap<PathBuf, Vec<PathBuf>>,
) -> DepGraph {
    from_typed_maps(root, import_edges(forward), import_edges(reverse))
}

fn import_edges(paths: HashMap<PathBuf, Vec<PathBuf>>) -> EdgeMap {
    paths
        .into_iter()
        .map(|(file, targets)| {
            let imports = targets
                .into_iter()
                .map(|target| (NodeId::file(target), EdgeKind::Import))
                .collect();
            (NodeId::file(file), imports)
        })
        .collect()
}

/// Construct a graph directly from typed edge maps for tests that need non-File nodes.
pub(crate) fn from_typed_maps(root: PathBuf, forward: EdgeMap, reverse: EdgeMap) -> DepGraph {
    DepGraph {
        root,
        edges: edge_index_from_test_maps(forward, reverse),
        callable_nodes_by_file: fx_map(),
        callable_export_resolutions: fx_map(),
        module_files: fx_map(),
        resolved_call_sites: Vec::new(),
        assertion_call_sites: AssertionCallSites::default(),
        call_execution: fx_map(),
        opaque_external_members: fx_map(),
        call_prerequisites: CallPrerequisites::default(),
        class_declarations: Vec::new(),
        class_ancestry: Default::default(),
        call_sites_by_file: fx_map(),
        vitest_setup_projects: Vec::new(),
        playwright_owners: Default::default(),
        effective_edges: std::sync::OnceLock::new(),
        go: Default::default(),
        swift_warnings: Vec::new(),
        launch_gaps: Vec::new(),
        name_gaps: Vec::new(),
        version_gaps: Vec::new(),
        native_unknowns: fx_map(),
        csharp_files: fx_map(),
        native_syntax_gaps: fx_map(),
        supplemental_references: fx_set(),
        parse_errors: HashMap::new(),
        resource_edge_details: fx_map(),
        selector_import_sites: SelectorImportSites::default(),
        unresolved_playwright_projects: Vec::new(),
        resource_diagnostics: Vec::new(),
        playwright_navigations: Default::default(),
        skipped_http_helpers: Vec::new(),
        browser_setting_warnings: Vec::new(),
        import_targets: fx_map(),
        backend_route_files: crate::fx::fx_set(),
        root_mock_boundaries: fx_map(),
        rust_test_facts: Default::default(),
        dotnet_configured_projects: Vec::new(),
        dotnet_solution_errors: Vec::new(),
        dotnet_project_diagnostics: Vec::new(),
    }
}
impl DepGraph {
    pub(crate) fn without_class_ancestry_metadata(mut self) -> Self {
        self.class_ancestry = Default::default();
        self
    }

    pub(crate) fn vitest_setup_edges_materialized(&self) -> bool {
        self.effective_edges.get().is_some()
    }

    pub(crate) fn build_with_plan_file_list_config_and_check_facts(
        root: &Path,
        tsconfig: &TsConfig,
        plan: GraphBuildPlan,
        files: Vec<PathBuf>,
        config_path: Option<&Path>,
        facts: &crate::codebase::check_facts::CheckFactMap,
    ) -> Result<Self> {
        let graph_files = GraphFiles::from_files(files);
        Self::build_with_plan_files_config_and_facts(
            root,
            tsconfig,
            plan,
            &graph_files,
            config_path,
            Some(facts as &dyn TsFactLookup),
        )
    }

    pub(crate) fn build_with_plan_file_list_and_check_facts(
        root: &Path,
        tsconfig: &TsConfig,
        plan: GraphBuildPlan,
        files: Vec<PathBuf>,
        facts: &crate::codebase::check_facts::CheckFactMap,
    ) -> Result<Self> {
        Self::build_with_plan_file_list_config_and_check_facts(
            root, tsconfig, plan, files, None, facts,
        )
    }

    pub(crate) fn build_with_plan_files_and_facts(
        root: &Path,
        tsconfig: &TsConfig,
        plan: GraphBuildPlan,
        graph_files: &GraphFiles,
        facts: Option<&dyn TsFactLookup>,
    ) -> Result<Self> {
        Self::build_with_plan_files_config_and_facts(root, tsconfig, plan, graph_files, None, facts)
    }
}

pub(super) fn collect_swift_edges(
    root: &Path,
    tsconfig: &TsConfig,
    all_files: &[PathBuf],
    config_options: Option<&GraphConfigOptions>,
) -> Vec<Edge> {
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let Some(config_options) = config_options else {
        return Vec::new();
    };
    collect_swift_edges_with_facts(
        SwiftEdgeInputs {
            root,
            tsconfig,
            tsconfig_catalog: None,
            all_files,
            config_options: Some(config_options),
            ts_facts: None,
            prepared_facts: None,
            sources: None,
            session: &session,
            reverse_seeds: None,
        },
        session.interner(),
    )
}

pub(crate) fn ts_fact_context_for_plan(root: &Path, plan: GraphBuildPlan) -> TsFactContext {
    let options = graph_config_options_for_plan(root, plan);
    ts_fact_context_from_options(root, plan, options.as_ref())
}

include!("test_support/config_plan.rs");
