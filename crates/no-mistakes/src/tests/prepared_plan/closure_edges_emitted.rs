use super::{ClosureFiles, ClosureScope};
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::dependencies::graph::GraphFiles;
use crate::fx::{fx_map, FxHashMap};
use crate::tests::prepared_plan::PreparedTestPlanRequest;
use std::path::PathBuf;

pub(in crate::tests::prepared_plan) fn emitted_source_map(
    request: &PreparedTestPlanRequest,
    discovery_lookup: &GraphFiles,
) -> FxHashMap<PathBuf, Vec<PathBuf>> {
    let mut map: FxHashMap<PathBuf, Vec<PathBuf>> = fx_map();
    if request.tsconfig_catalog.has_emit_layouts() {
        for (source, emitted) in request
            .tsconfig_catalog
            .emitted_outputs(discovery_lookup.indexable().iter().map(PathBuf::as_path))
        {
            map.entry(emitted).or_default().push(source);
        }
    }
    map
}

pub(super) fn admit_with_emitted_sources(
    target: PathBuf,
    scope: &ClosureScope<'_>,
    files: &mut ClosureFiles,
    next: &mut Vec<PathBuf>,
) {
    let is_virtual = scope.lookup.is_virtual_emitted_output(&target);
    let mut push = |path: PathBuf, skip_frontier: bool| {
        if files.included.insert(path.clone()) {
            files.paths.push(path.clone());
            files.added_count += 1;
            if !skip_frontier
                && is_indexable(&path)
                && (scope.explicit_set.contains(&path) || !scope.excluded_configs.contains(&path))
            {
                next.push(path);
            }
        }
    };
    let sources = scope.emitted_sources.get(&target);
    push(target, is_virtual);
    if let Some(sources) = sources {
        for source in sources {
            push(source.clone(), false);
        }
    }
}

pub(in crate::tests::prepared_plan) fn build_final_graph_files_excluding(
    request: &PreparedTestPlanRequest,
    files: Vec<PathBuf>,
    extra_excluded: &[PathBuf],
) -> GraphFiles {
    let mut excluded = request.excluded_configs.clone();
    excluded.extend(extra_excluded.iter().cloned());
    let mut graph_files = GraphFiles::from_files_with_resource_candidates_excluding_indexable(
        files,
        request.resource_candidates.clone(),
        &excluded,
    );
    for path in &request.seed_inventory.explicit_inputs {
        graph_files.add_explicit_root(path);
    }
    graph_files
}

pub(in crate::tests::prepared_plan) fn discovery_playwright_plan(
    request: &PreparedTestPlanRequest,
) -> Result<Option<crate::codebase::check_facts::PlaywrightFactPlan>, String> {
    if !(request.graph_plan.playwright_routes
        || request.graph_plan.playwright_integration_routes
        || request.graph_plan.playwright_selectors)
    {
        return Ok(None);
    }
    let discovery_visible = request
        .visible_paths
        .with_request_paths(&request.root, &request.discovery_files);
    request
        .prepared_graph_config
        .scoped_playwright_fact_plan(
            &request.root,
            &request.tsconfig,
            &discovery_visible,
            Some(&request.tsconfig_catalog),
        )
        .map_err(|error| format!("{error:#}"))
}
