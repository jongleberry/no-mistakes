use super::{
    is_mocked_module_edge, node_file, BlockedMocks, MockPathDecision, MockScope, VitestMockFilter,
};
use no_mistakes_core::codebase::dependencies::graph::{
    DepGraph, EdgeKind, NodeId, VitestSetupField,
};
use no_mistakes_core::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use std::collections::VecDeque;
use std::path::Path;
use std::path::PathBuf;

type VisitKey = (NodeId, MockScope);
type DeferredEdge = (VisitKey, VisitKey, EdgeKind);
type ParentMap = FxHashMap<VisitKey, (VisitKey, EdgeKind)>;

pub(super) enum ReachResult {
    /// A global bypass was reached; keep every candidate for this test.
    Unproven,
    /// Map from reachable changed file to a forward parent table path (test -> changed).
    Reachable(FxHashMap<PathBuf, Vec<(NodeId, EdgeKind)>>),
}

pub(super) fn path_hits_mock(
    graph: &DepGraph,
    test: &Path,
    path: &[(NodeId, EdgeKind)],
    blocked: &BlockedMocks,
) -> bool {
    let mut curr_file: Option<&Path> = Some(test);
    let mut scope = MockScope::Test;
    for (prev_node, kind) in path {
        scope = next_mock_scope(scope, *kind);
        let next_file = node_file(prev_node);
        if scope != MockScope::Unmocked && is_mocked_module_edge(*kind) {
            if let (Some(importer), Some(target)) = (curr_file, next_file) {
                let active = if scope == MockScope::Setup {
                    &blocked.setup
                } else {
                    &blocked.test
                };
                if active.contains(target) || graph.is_erased_vitest_mock_edge(importer, target) {
                    return true;
                }
            }
        }
        curr_file = next_file;
    }
    false
}

impl VitestMockFilter<'_> {
    pub(super) fn slow_check(
        &self,
        test: &Path,
        changed: &Path,
        blocked: BlockedMocks,
    ) -> MockPathDecision {
        let mut cache = self.reach_cache.borrow_mut();
        let entry = cache
            .entry(test.to_path_buf())
            .or_insert_with(|| self.forward_reach(test, blocked));
        match entry {
            ReachResult::Unproven => MockPathDecision::KeepOriginal,
            ReachResult::Reachable(map) => match map.get(changed) {
                Some(path) => MockPathDecision::KeepAlternate(path.clone()),
                None => MockPathDecision::Drop,
            },
        }
    }

    fn forward_reach(&self, test: &Path, mut active_blocked: BlockedMocks) -> ReachResult {
        let start = NodeId::file(test);
        let mut visited: FxHashSet<VisitKey> = fx_set();
        let mut parents: ParentMap = fx_map();
        let mut queue: VecDeque<VisitKey> = VecDeque::new();
        let mut deferred: FxHashMap<PathBuf, Vec<DeferredEdge>> = fx_map();
        let mut reached: FxHashMap<PathBuf, Vec<(NodeId, EdgeKind)>> = fx_map();

        visited.insert((start.clone(), MockScope::Test));
        queue.push_back((start, MockScope::Test));

        while let Some((curr, scope)) = queue.pop_front() {
            if let Some(file) = node_file(&curr) {
                if self.changed_set.contains(file) && !reached.contains_key(file) {
                    reached.insert(
                        file.to_path_buf(),
                        reconstruct(&(curr.clone(), scope), &parents),
                    );
                }
                if scope != MockScope::Unmocked {
                    if let Some(facts) = self.graph.vitest_mock_facts(file) {
                        if facts.has_global_bypass {
                            return ReachResult::Unproven;
                        }
                        for bypassed in &facts.bypassed {
                            let removed = active_blocked.setup.remove(bypassed)
                                | active_blocked.test.remove(bypassed);
                            if removed {
                                if let Some(pending) = deferred.remove(bypassed) {
                                    for (from, to, kind) in pending {
                                        if visited.insert(to.clone()) {
                                            parents.insert(to.clone(), (from, kind));
                                            queue.push_back(to);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let Some(neighbors) = self.graph.dependencies_of_node(&curr) else {
                continue;
            };
            for (next, kind) in neighbors {
                if matches!(kind, EdgeKind::SymbolImportUnknown | EdgeKind::RustMod) {
                    continue;
                }
                let next_scope = next_mock_scope(scope, *kind);
                if next_scope != MockScope::Unmocked && is_mocked_module_edge(*kind) {
                    if let (Some(importer), Some(target)) = (node_file(&curr), node_file(next)) {
                        if self.graph.is_erased_vitest_mock_edge(importer, target) {
                            continue;
                        }
                        let active = if next_scope == MockScope::Setup {
                            &active_blocked.setup
                        } else {
                            &active_blocked.test
                        };
                        if active.contains(target) {
                            deferred.entry(target.to_path_buf()).or_default().push((
                                (curr.clone(), scope),
                                (next.clone(), next_scope),
                                *kind,
                            ));
                            continue;
                        }
                    }
                }
                let key = (next.clone(), next_scope);
                if visited.insert(key.clone()) {
                    parents.insert(key.clone(), ((curr.clone(), scope), *kind));
                    queue.push_back(key);
                }
            }
        }
        ReachResult::Reachable(reached)
    }
}

/// Returns `(parent_node, edge_kind)` steps ordered from `test` back to `changed`,
/// matching `reason_from_path`'s convention.
fn reconstruct(hit: &VisitKey, parents: &ParentMap) -> Vec<(NodeId, EdgeKind)> {
    let mut steps = Vec::new();
    let mut curr = hit;
    while let Some((prev, kind)) = parents.get(curr) {
        steps.push((curr.0.clone(), *kind));
        curr = prev;
    }
    steps.reverse();
    steps
}

fn next_mock_scope(scope: MockScope, kind: EdgeKind) -> MockScope {
    match kind {
        EdgeKind::VitestSetup(VitestSetupField::GlobalSetup | VitestSetupField::GlobalTeardown)
        | EdgeKind::ProcessSpawn => MockScope::Unmocked,
        EdgeKind::VitestSetup(
            VitestSetupField::SetupFiles | VitestSetupField::SetupFilesAfterEnv,
        ) if scope == MockScope::Test => MockScope::Setup,
        _ => scope,
    }
}
