use super::loader_uses::{loads, resolve_use, Load, LoaderUse};
use super::{CheckFactMap, DepGraph, HashSet, PathBuf};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Uses {
    pub(super) positions: Vec<Vec<u32>>,
    pub(super) initializers: HashMap<PathBuf, bool>,
}

// A wrapper can run another module's loader without containing an import()
// itself. Only apply loader relevance when recording the endpoint.
pub(super) fn collect(
    graph: &DepGraph,
    shared: &CheckFactMap,
    visible_files: &no_mistakes_core::fx::PathSet,
    mocks: &HashSet<PathBuf>,
    calls: &[LoaderUse],
) -> HashMap<Load, Uses> {
    let mut uses = HashMap::<Load, Uses>::new();
    let mut pending: Vec<_> = calls.iter().cloned().enumerate().collect();
    let mut seen = HashSet::new();
    while let Some((root, call)) = pending.pop() {
        let origin = &calls[root];
        for loader in resolve_use(graph, shared, visible_files, mocks, &call) {
            // A definite path can supersede an uncertain visit, even in a cycle.
            let uncertain = call.timing_uncertain || loader.local.is_none();
            if !seen.insert((
                root,
                loader.file.clone(),
                loader.local.clone(),
                call.member.clone(),
                uncertain,
            )) {
                continue;
            }
            for load in loads(shared, &loader) {
                let entry = uses.entry(load).or_default();
                if origin.initializer {
                    entry
                        .initializers
                        .entry(origin.source.clone())
                        .and_modify(|prior| *prior &= uncertain)
                        .or_insert(uncertain);
                } else {
                    entry.positions.extend_from_slice(&origin.positions);
                }
            }
            if !origin.initializer && origin.positions.is_empty() {
                continue;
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
                        pending.push((
                            root,
                            LoaderUse {
                                source: loader.file.clone(),
                                specifier: specifier.clone(),
                                name: next.name.clone(),
                                member: next.member.clone(),
                                positions: Vec::new(),
                                initializer: true,
                                timing_uncertain: uncertain
                                    || caller.uncertain
                                    || caller.binding.is_none()
                                    || call.member != caller.member,
                            },
                        ));
                    }
                }
            }
        }
    }
    uses
}
