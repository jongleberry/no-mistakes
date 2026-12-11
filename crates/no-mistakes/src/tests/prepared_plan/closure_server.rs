// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::closure_edges::{
    advance_frontier, frontier_facts_complete, initial_frontier, ClosureFiles, ClosureScope,
};
use super::PreparedTestPlanRequest;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::fx::{fx_map, FxHashMap, PathSet};

pub(super) fn collect_server_route_closures(
    request: &PreparedTestPlanRequest,
    facts: &dyn TsFactLookup,
    scope: &ClosureScope<'_>,
) -> FxHashMap<String, PathSet> {
    let mut closures = fx_map();
    for (project, seeds) in &request.seed_inventory.server_route_seeds {
        let mut files = ClosureFiles {
            included: seeds.iter().cloned().collect(),
            ..ClosureFiles::default()
        };
        let mut frontier = initial_frontier(seeds, scope.explicit_set, scope.excluded_configs);
        let mut complete = true;
        while !frontier.is_empty() {
            if !frontier_facts_complete(&frontier, facts) {
                complete = false;
                break;
            }
            frontier = advance_frontier(
                &frontier,
                |path| facts.get_ts_facts(path),
                scope,
                &mut files,
            );
        }
        if complete {
            closures.insert(project.clone(), files.included);
        }
    }
    closures
}
