use super::batch::{collect_demand, BatchCheckFactRequest, CollectedDemand, FactDemand};
use crate::codebase::analysis_session::AnalysisSession;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

mod references;
use references::Key;

pub(super) fn collect(
    session: &AnalysisSession,
    requests: &[BatchCheckFactRequest],
    demands: &mut BTreeMap<PathBuf, Vec<FactDemand>>,
) -> Vec<CollectedDemand> {
    if !requests
        .iter()
        .any(|request| request.plan.playwright_test_flow)
    {
        return Vec::new();
    }
    let mut pending = BTreeSet::new();
    for (index, request) in requests
        .iter()
        .enumerate()
        .filter(|(_, r)| r.plan.playwright_test_flow)
    {
        if let Some(plan) = &request.playwright {
            pending.extend(
                plan.flow_tests()
                    .iter()
                    .map(|path| (path.clone(), index, Key::Spec)),
            );
        }
    }
    let mut seen = BTreeSet::new();
    let mut positions = BTreeMap::new();
    let mut collected = Vec::new();
    while !pending.is_empty() && crate::invocation::check_timeout().is_ok() {
        let current = std::mem::take(&mut pending);
        let wave = current
            .iter()
            .map(|(path, _, _)| path.clone())
            .filter_map(|path| demands.remove(&path).map(|variants| (path, variants)));
        let (cached, uncached): (Vec<_>, Vec<_>) = wave.partition(|(path, _)| {
            crate::ast::current_request_parse_cache().is_some_and(|cache| cache.contains_path(path))
        });
        let observer = crate::diagnostics::current();
        let mut results: Vec<_> = cached
            .into_iter()
            .filter_map(|(path, variants)| collect_demand(session, requests, path, variants))
            .collect();
        results.extend(
            uncached
                .into_par_iter()
                .filter_map(|(path, variants)| {
                    crate::diagnostics::with_observer(observer.clone(), || {
                        collect_demand(session, requests, path, variants)
                    })
                })
                .collect::<Vec<_>>(),
        );
        // A later wave may ask for another export from an already prepared barrel.
        for result in results {
            positions.insert(result.0.clone(), collected.len());
            collected.push(result);
        }
        for (path, request, key) in current {
            let Some(&position) = positions.get(&path) else {
                continue;
            };
            let (_, variants, facts) = &collected[position];
            let Some(facts) = variants.iter().zip(facts).find_map(|(variant, facts)| {
                (variant.request == request && variant.plan.playwright_test_flow)
                    .then_some(facts.as_ref())
                    .flatten()
            }) else {
                continue;
            };
            let Some(resolver) = requests[request]
                .playwright
                .as_ref()
                .and_then(|plan| plan.module_resolution())
            else {
                continue;
            };
            references::visit(facts, key, |specifier, key| {
                if let Some(target) = resolver.support_path(specifier, &path) {
                    let demand = (target, request, key);
                    if seen.insert(demand.clone()) {
                        pending.insert(demand);
                    }
                }
            });
        }
    }
    for variants in demands.values_mut() {
        for variant in variants {
            variant.plan.playwright_test_flow = false;
        }
    }
    collected
}
