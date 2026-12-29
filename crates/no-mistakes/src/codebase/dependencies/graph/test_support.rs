use super::{
    collect_swift_edges_with_facts, DepGraph, Edge, GraphConfigOptions, Path, PathInterner,
    SwiftEdgeInputs, TsConfig,
};
use std::path::PathBuf;

mod edge_maps;
mod external;
mod graph_files;
mod playwright;

pub(crate) use edge_maps::add_distinct_worker_file_edges;
pub(super) use edge_maps::add_queue_edges;
pub(super) use external::graph_config_options_for_plan;
pub use external::{from_raw_maps, from_typed_maps, merge_import_target, ts_fact_context_for_plan};
pub(super) use playwright::{collect_playwright_route_edges, run_playwright_selector_analysis};

pub(super) fn test_interner() -> PathInterner {
    PathInterner::new()
}

impl DepGraph {
    pub(crate) fn without_class_ancestry_metadata(mut self) -> Self {
        self.class_ancestry = Default::default();
        self
    }

    pub(crate) fn vitest_setup_edges_materialized(&self) -> bool {
        self.effective_edges.get().is_some()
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
            route_projection: Default::default(),
            root,
            tsconfig,
            tsconfig_catalog: None,
            all_files,
            resource_candidates: all_files,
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
