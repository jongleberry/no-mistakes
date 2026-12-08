// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::closure_edges::{advance_frontier, frontier_facts_complete, initial_frontier};
use super::PreparedTestPlanRequest;
use crate::codebase::dependencies::graph::{GraphFiles, TsFactLookup};
use crate::codebase::ts_resolver::ScopedImportResolver;
use crate::fx::{fx_map, FxHashMap, PathSet};

pub(super) fn collect_server_route_closures(
    request: &PreparedTestPlanRequest,
    facts: &dyn TsFactLookup,
    resolver: &ScopedImportResolver<'_>,
    discovery_lookup: &GraphFiles,
    explicit_set: &PathSet,
) -> FxHashMap<String, PathSet> {
    let mut closures = fx_map();
    for (project, seeds) in &request.seed_inventory.server_route_seeds {
        let mut included: PathSet = seeds.iter().cloned().collect();
        let mut frontier = initial_frontier(seeds, explicit_set, &request.excluded_configs);
        let mut scratch_files = Vec::new();
        let mut scratch_count = 0usize;
        let mut complete = true;
        while !frontier.is_empty() {
            if !frontier_facts_complete(&frontier, facts) {
                complete = false;
                break;
            }
            frontier = advance_frontier(
                &frontier,
                |path| facts.get_ts_facts(path),
                resolver,
                request.prepared_graph_config.workspace(),
                discovery_lookup,
                explicit_set,
                &request.excluded_configs,
                &mut included,
                &mut scratch_files,
                &mut scratch_count,
            );
        }
        if complete {
            closures.insert(project.clone(), included);
        }
    }
    closures
}
