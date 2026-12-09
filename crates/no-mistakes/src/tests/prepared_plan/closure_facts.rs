// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::closure_edges::advance_frontier;
use super::PreparedTestPlanRequest;
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::dependencies::graph::{GraphFiles, TsFactLookup};
use crate::codebase::ts_resolver::ScopedImportResolver;
use crate::codebase::ts_source::facts::{
    collect_ts_facts_with_context_and_sources, TsFactContext, TsFactPlan,
};
use crate::fx::PathSet;
use std::path::PathBuf;

#[expect(
    clippy::too_many_arguments,
    reason = "wave closure collection shares the prepared resolver, discovery lookup, and closure counters"
)]
pub(super) fn collect_ts_closure_facts(
    request: &PreparedTestPlanRequest,
    fact_plan: TsFactPlan,
    fact_context: &TsFactContext,
    discovery_lookup: &GraphFiles,
    resolver: &ScopedImportResolver<'_>,
    explicit_set: &PathSet,
    included_set: &mut PathSet,
    final_files: &mut Vec<PathBuf>,
    closure_count: &mut usize,
    mut frontier: Vec<PathBuf>,
) -> Box<dyn TsFactLookup> {
    let mut ts_facts = request.prepared_test_projects.graph_facts().clone();
    let indexable_seeds = request
        .seed_inventory
        .seed_files
        .iter()
        .filter(|path| is_indexable(path))
        .count();
    let broad_scope = indexable_seeds * 3 >= discovery_lookup.indexable().len() * 2;
    let mut parsed_discovery = false;
    while !frontier.is_empty() {
        let to_parse: Vec<PathBuf> = if broad_scope && !parsed_discovery {
            parsed_discovery = true;
            let mut paths = discovery_lookup.indexable().to_vec();
            paths.extend(frontier.iter().cloned());
            crate::codebase::ts_source::sort_os_str_paths(&mut paths);
            paths.dedup();
            paths.retain(|path| !ts_facts.contains_key(path));
            paths
        } else {
            frontier
                .iter()
                .filter(|path| !ts_facts.contains_key(path))
                .cloned()
                .collect()
        };
        if !to_parse.is_empty() {
            ts_facts.extend(collect_ts_facts_with_context_and_sources(
                &to_parse,
                fact_plan,
                fact_context,
                &request.sources,
            ));
        }
        frontier = advance_frontier(
            &frontier,
            |path| ts_facts.get(path),
            resolver,
            request.prepared_graph_config.workspace(),
            discovery_lookup,
            explicit_set,
            &request.excluded_configs,
            included_set,
            final_files,
            closure_count,
        );
    }
    Box::new(ts_facts)
}
