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

pub(super) struct ClosureWave<'a> {
    pub(super) explicit_set: &'a PathSet,
    pub(super) included_set: &'a mut PathSet,
    pub(super) final_files: &'a mut Vec<PathBuf>,
    pub(super) closure_count: &'a mut usize,
    pub(super) frontier: Vec<PathBuf>,
}

pub(super) fn collect_ts_closure_facts(
    request: &PreparedTestPlanRequest,
    fact_plan: TsFactPlan,
    fact_context: &TsFactContext,
    discovery_lookup: &GraphFiles,
    resolver: &ScopedImportResolver<'_>,
    wave: ClosureWave<'_>,
) -> Box<dyn TsFactLookup> {
    let ClosureWave {
        explicit_set,
        included_set,
        final_files,
        closure_count,
        mut frontier,
    } = wave;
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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "closure_facts_tests.rs"]
mod tests;
