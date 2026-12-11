use super::batch::{collect_demand, BatchCheckFactRequest, CollectedDemand, FactDemand};
use crate::codebase::analysis_session::AnalysisSession;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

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
    let mut pending = requests
        .iter()
        .filter(|request| request.plan.playwright_test_flow)
        .filter_map(|request| request.playwright.as_ref())
        .flat_map(|playwright| playwright.flow_tests().iter().cloned())
        .collect::<BTreeSet<_>>();
    let mut collected = Vec::new();
    while !pending.is_empty() && crate::invocation::check_timeout().is_ok() {
        let wave = std::mem::take(&mut pending)
            .into_iter()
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
        for (path, variants, facts) in &results {
            for (variant, facts) in variants.iter().zip(facts) {
                if let Some(facts) = facts.as_ref().filter(|_| variant.plan.playwright_test_flow) {
                    let request = &requests[variant.request];
                    pending.extend(
                        support_paths(request, path, facts)
                            .filter(|path| demands.contains_key(path)),
                    );
                }
            }
        }
        collected.extend(results);
    }
    for variants in demands.values_mut() {
        for variant in variants {
            variant.plan.playwright_test_flow = false;
        }
    }
    collected
}

fn support_paths<'a>(
    request: &'a BatchCheckFactRequest,
    path: &'a Path,
    facts: &'a super::CheckFileFacts,
) -> impl Iterator<Item = PathBuf> + 'a {
    let resolver = request
        .playwright
        .as_ref()
        .and_then(|plan| plan.module_resolution());
    facts
        .ts
        .imported_bindings
        .iter()
        .filter(|binding| !binding.is_type_only)
        .map(|binding| binding.specifier.as_str())
        .chain(
            facts
                .ts
                .exported_bindings
                .iter()
                .filter_map(|binding| binding.specifier.as_deref()),
        )
        .chain(facts.ts.star_reexport_specifiers.iter().map(String::as_str))
        .filter_map(move |specifier| resolver?.support_path(specifier, path))
}
