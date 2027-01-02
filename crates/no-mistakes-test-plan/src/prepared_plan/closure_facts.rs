use super::closure_edges::{advance_frontier, ClosureFiles, ClosureScope};
use super::PreparedTestPlanRequest;
use no_mistakes_core::codebase::dependencies::extract::is_indexable;
use no_mistakes_core::codebase::dependencies::graph::TsFactLookup;
use no_mistakes_core::codebase::ts_source::facts::{
    collect_ts_facts_with_context_and_sources, TsFactContext, TsFactMap, TsFactPlan,
};
use rayon::prelude::*;
use std::path::PathBuf;

pub(super) fn extend_ts_facts(
    request: &PreparedTestPlanRequest,
    facts: &mut TsFactMap,
    paths: &[PathBuf],
    plan: TsFactPlan,
    context: &TsFactContext,
) {
    // Cargo can embed TS resources with include_str! without using any JS
    // facts. Keep read-policy warnings on exactly the usual inputs. A server
    // closure still needs per-file completeness, and observations use the AST.
    if plan.is_empty()
        && request.seed_inventory.server_route_seeds.is_empty()
        && context.fixture_reads.is_none()
        && context.json_key_uses.is_none()
    {
        let files = no_mistakes_core::codebase::ts_source::deduplicate_analysis_paths(
            paths.iter().filter(|path| is_indexable(path)),
        );
        files
            .par_iter()
            .map(|path| {
                no_mistakes_core::invocation::check_timeout()
                    .ok()
                    .map(|()| path)
            })
            .while_some()
            .for_each(|path| {
                let _ = request.sources.read_source_path(path);
            });
        return;
    }
    facts.extend(collect_ts_facts_with_context_and_sources(
        paths,
        plan,
        context,
        &request.sources,
    ));
}

pub(super) fn collect_ts_closure_facts(
    request: &PreparedTestPlanRequest,
    fact_plan: TsFactPlan,
    fact_context: &TsFactContext,
    scope: &ClosureScope<'_>,
    files: &mut ClosureFiles,
    mut frontier: Vec<PathBuf>,
) -> Box<dyn TsFactLookup> {
    let mut ts_facts = request.prepared_test_projects.graph_facts().clone();
    let senders = &request.seed_inventory.senders;
    let bodies = senders.missing(|p| ts_facts.contains_key(p));
    if !bodies.is_empty() {
        extend_ts_facts(request, &mut ts_facts, &bodies, fact_plan, fact_context);
    }
    senders.admit(request, files, &mut frontier, |p| {
        ts_facts
            .get(p)
            .is_some_and(|f| f.defines_queue_sender_factory())
    });
    let indexable_seeds = request
        .seed_inventory
        .seed_files
        .iter()
        .filter(|path| is_indexable(path))
        .count();
    let broad_scope = indexable_seeds * 3 >= scope.lookup.indexable().len() * 2;
    let mut parsed_discovery = false;
    while !frontier.is_empty() {
        let to_parse: Vec<PathBuf> = if broad_scope && !parsed_discovery {
            parsed_discovery = true;
            let mut paths = scope.lookup.indexable().to_vec();
            paths.extend(frontier.iter().cloned());
            no_mistakes_core::codebase::ts_source::sort_os_str_paths(&mut paths);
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
            extend_ts_facts(request, &mut ts_facts, &to_parse, fact_plan, fact_context);
        }
        // Only imports and full call records can grow the frontier.
        if !fact_plan.imports && !fact_plan.function_calls {
            break;
        }
        frontier = advance_frontier(&frontier, |path| ts_facts.get(path), scope, files);
    }
    Box::new(ts_facts)
}

#[cfg(test)]
#[path = "closure_facts_tests.rs"]
mod tests;
