use super::loader_relevance::loader_relevant;
use super::loader_uses::{resolve_use, LoaderUse};
use super::{CheckFactMap, DepGraph, HashSet, PathBuf};
use std::collections::HashMap;

// A wrapper can run another module's loader without containing an import()
// itself. Only apply loader relevance when recording the endpoint.
pub(super) fn collect(
    graph: &DepGraph,
    shared: &CheckFactMap,
    visible_files: &no_mistakes_core::fx::PathSet,
    mocks: &HashSet<PathBuf>,
    calls: &[LoaderUse],
) -> HashMap<PathBuf, bool> {
    let mut initialized = HashMap::new();
    let mut pending: Vec<_> = calls
        .iter()
        .filter(|call| call.initializer)
        .cloned()
        .collect();
    let mut seen = HashSet::new();
    while let Some(call) = pending.pop() {
        for loader in resolve_use(graph, shared, visible_files, mocks, &call) {
            // A definite path can supersede an uncertain visit, even in a cycle.
            let uncertain = call.timing_uncertain || loader.local.is_none();
            if !seen.insert((
                loader.file.clone(),
                loader.local.clone(),
                call.member.clone(),
                uncertain,
            )) {
                continue;
            }
            if loader_relevant(shared, &loader) {
                initialized
                    .entry(loader.file.clone())
                    .and_modify(|prior| *prior &= uncertain)
                    .or_insert(uncertain);
            }
            let Some(facts) = shared
                .ts
                .get(&loader.file)
                .and_then(|facts| facts.dynamic_imports.as_ref())
            else {
                continue;
            };
            for (specifier, nested) in &facts.bun.loader_calls {
                for next in nested {
                    for caller in &next.callers {
                        if matches!((&loader.local, &caller.binding), (Some(a), Some(b)) if a != b)
                            || matches!((&call.member, &caller.member), (Some(a), Some(b)) if a != b)
                        {
                            continue;
                        }
                        pending.push(LoaderUse {
                            source: loader.file.clone(),
                            specifier: specifier.clone(),
                            name: next.name.clone(),
                            member: next.member.clone(),
                            initializer: true,
                            timing_uncertain: uncertain
                                || caller.uncertain
                                || caller.binding.is_none()
                                || call.member != caller.member,
                        });
                    }
                }
            }
        }
    }
    initialized
}
