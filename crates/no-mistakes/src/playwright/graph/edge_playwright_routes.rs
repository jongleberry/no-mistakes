use crate::codebase::analysis_session::PathInterner;
use crate::codebase::dependencies::graph::{Edge, EdgeKind, NodeId, TsFactLookup};
use crate::codebase::playwright_hooks::{PlaywrightGraphScope, PlaywrightRouteEdges};
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::playwright::analysis::{pipeline_routes, types::Edge as PlaywrightEdge};
use crate::playwright::{
    config::{load_settings_from_visible, Settings},
    integration_routes,
};
use no_mistakes_invocation::RepoPath;
use rayon::prelude::*;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

#[path = "edge_playwright_direct_edges.rs"]
mod playwright_direct_edges;
#[path = "edge_playwright_navigations.rs"]
mod playwright_navigations;
#[path = "edge_playwright_route_layouts.rs"]
mod playwright_route_layouts;
#[path = "edge_playwright_sveltekit.rs"]
mod sveltekit_edges;
#[doc(hidden)]
pub use playwright_route_layouts::collect_layout_chain_files_from_file_set;
use playwright_route_layouts::{collect_intercepted_pages, with_layouts};

/// Build Playwright route-test edges for every resolved frontend app.
/// Ad hoc callers without prepared settings load a single app from disk.
#[doc(hidden)]
pub fn collect_playwright_route_edges_from_snapshot(
    root: &Path,
    config_path: Option<&Path>,
    all_files: &[PathBuf],
    facts: Option<&dyn TsFactLookup>,
    (snapshot, tsconfig, catalog): (
        &VisiblePathSnapshot,
        &crate::codebase::ts_resolver::TsConfig,
        Option<&crate::codebase::ts_resolver::TsConfigCatalog>,
    ),
    prepared_settings: PlaywrightGraphScope<'_>,
    interner: &PathInterner,
) -> PlaywrightRouteEdges {
    let loaded;
    let settings = if prepared_settings.settings.is_empty() {
        let Ok(settings) = load_settings_from_visible(root, config_path, &[], None, None, snapshot)
        else {
            return PlaywrightRouteEdges::default();
        };
        loaded = [settings];
        &loaded[..]
    } else {
        prepared_settings.settings
    };
    let kit_workspace =
        crate::playwright::sveltekit::detect_sveltekit_workspace(root, snapshot, facts);
    let mut routes = PlaywrightRouteEdges::default();
    for settings in settings {
        let app = collect_playwright_route_edges_for_settings(
            root,
            all_files,
            facts,
            (
                snapshot,
                tsconfig,
                catalog,
                prepared_settings,
                &kit_workspace,
            ),
            settings,
            interner,
        );
        routes.edges.extend(app.edges);
        routes.navigations.extend(app.navigations);
    }
    routes.edges.par_sort_unstable();
    routes.edges.dedup();
    routes.navigations.sort();
    routes
}

include!("edge_playwright_routes_app.rs");

#[path = "next_config_edges.rs"]
mod config;
