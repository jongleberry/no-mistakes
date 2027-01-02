use no_mistakes_core::codebase::dependencies::graph::{
    DepGraph, EdgeKind, NodeId, VitestSetupField,
};
use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use no_mistakes_core::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use no_mistakes_core::integration_tests::types::ConfigProject;
use no_mistakes_core::tests::{TestFramework, Warning};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

mod setups;
mod walk;

/// Decision returned by [`VitestMockFilter::check_path`].
pub enum MockPathDecision {
    Drop,
    KeepOriginal,
    KeepAlternate(Vec<(NodeId, EdgeKind)>),
}

/// Recall-safe filter that drops Vitest candidate `(test, changed)` pairs only
/// when every dependency path from `test` (and its setup files) to `changed`
/// is severed by proven full hoisted `vi.mock` replacements or erased
/// `vi.mock(import(...), factory)` references.
pub struct VitestMockFilter<'a> {
    root: &'a Path,
    graph: &'a DepGraph,
    discovered: &'a DiscoveredTests,
    changed_set: FxHashSet<PathBuf>,
    deleted_set: FxHashSet<PathBuf>,
    /// True when Vitest `typecheck` configuration is active or unresolved.
    typecheck_active_or_unresolved: bool,
    /// Per-test guaranteed setup files (`SetupFiles` / `SetupFilesAfterEnv`).
    setup_cache: RefCell<FxHashMap<PathBuf, Vec<PathBuf>>>,
    /// Per-test forward reachability result (which changed files are still reachable).
    reach_cache: RefCell<FxHashMap<PathBuf, walk::ReachResult>>,
}

impl<'a> VitestMockFilter<'a> {
    #[expect(clippy::too_many_arguments, reason = "borrowed planner inputs")]
    pub fn for_plan(
        framework: TestFramework,
        root: &'a Path,
        graph: &'a DepGraph,
        discovered: &'a DiscoveredTests,
        changed_files: &[PathBuf],
        deleted_files: &[PathBuf],
        warnings: &[Warning],
        setup_projects: &[ConfigProject],
    ) -> Option<Self> {
        if framework != TestFramework::Vitest || !graph.has_vitest_mock_plan() {
            return None;
        }
        let typecheck_active_or_unresolved = warnings
            .iter()
            .any(|w| w.message.contains("test.typecheck"))
            || setup_projects.iter().any(|p| {
                p.additional_suites.iter().any(|suite| {
                    suite.runs_by_default
                        || suite
                            .unresolved
                            .as_ref()
                            .is_some_and(|(_, name)| *name == "typecheck")
                })
            });
        Some(Self {
            root,
            graph,
            discovered,
            changed_set: changed_files.iter().cloned().collect(),
            deleted_set: deleted_files.iter().cloned().collect(),
            typecheck_active_or_unresolved,
            setup_cache: RefCell::new(fx_map()),
            reach_cache: RefCell::new(fx_map()),
        })
    }

    /// Checks whether every dependency path from `test` to `changed` is proven blocked.
    pub fn check_path(
        &self,
        test: &Path,
        changed: &Path,
        path: &[(NodeId, EdgeKind)],
    ) -> MockPathDecision {
        if test == changed || self.is_ineligible(test) {
            return MockPathDecision::KeepOriginal;
        }
        let Some(blocked) = self.blocked_for_test(test) else {
            return MockPathDecision::KeepOriginal;
        };
        // Fast path: if this exact candidate path crosses no blocked mock and no
        // erased mock edge, it is already an unmocked path.
        if !path_hits_mock(self.graph, test, path, &blocked) {
            return MockPathDecision::KeepOriginal;
        }
        self.slow_check(test, changed, blocked)
    }

    fn is_ineligible(&self, test: &Path) -> bool {
        if self.typecheck_active_or_unresolved {
            return true;
        }
        let Some(name) = test.file_name().and_then(|n| n.to_str()) else {
            return true;
        };
        if name.contains(".test-d.") || name.contains(".spec-d.") {
            return true;
        }
        self.graph
            .vitest_mock_facts(test)
            .is_some_and(|f| f.has_global_bypass)
    }

    /// Computes guaranteed mocked modules for `test`: union of proven full
    /// hoisted mocks from `test` and its guaranteed `setupFiles`, minus every
    /// bypass from either `setupFiles` or `test` and minus deleted files.
    /// Returns `None` if any guaranteed setup or `test` has a global bypass.
    fn blocked_for_test(&self, test: &Path) -> Option<FxHashSet<PathBuf>> {
        let mut blocked = fx_set();
        let mut bypassed = fx_set();
        for setup in &self.guaranteed_setups(test) {
            if let Some(facts) = self.graph.vitest_mock_facts(setup) {
                if facts.has_global_bypass {
                    return None;
                }
                blocked.extend(facts.full_mocks.iter().cloned());
                bypassed.extend(facts.bypassed.iter().cloned());
            }
        }
        if let Some(facts) = self.graph.vitest_mock_facts(test) {
            if facts.has_global_bypass {
                return None;
            }
            blocked.extend(facts.full_mocks.iter().cloned());
            bypassed.extend(facts.bypassed.iter().cloned());
        }
        for target in &bypassed {
            blocked.remove(target);
        }
        for deleted in &self.deleted_set {
            blocked.remove(deleted);
        }
        Some(blocked)
    }
}

pub(super) fn is_mocked_module_edge(kind: EdgeKind) -> bool {
    matches!(
        kind,
        EdgeKind::Import
            | EdgeKind::TypeImport
            | EdgeKind::DynamicImport
            | EdgeKind::ConditionalDynamicImport
            | EdgeKind::Require
            | EdgeKind::ConditionalRequire
            | EdgeKind::WorkspaceImport
            | EdgeKind::WorkspaceTypeImport
            | EdgeKind::ReactRender
            | EdgeKind::SymbolImport
            | EdgeKind::SymbolReexport
            | EdgeKind::SymbolTypeImport
            | EdgeKind::SymbolTypeReexport
    )
}

fn path_hits_mock(
    graph: &DepGraph,
    test: &Path,
    path: &[(NodeId, EdgeKind)],
    blocked: &FxHashSet<PathBuf>,
) -> bool {
    let mut curr_file: Option<&Path> = Some(test);
    let mut in_global = false;
    for (prev_node, kind) in path {
        if matches!(
            kind,
            EdgeKind::VitestSetup(VitestSetupField::GlobalSetup | VitestSetupField::GlobalTeardown)
        ) {
            in_global = true;
        }
        let next_file = node_file(prev_node);
        if !in_global && is_mocked_module_edge(*kind) {
            if let (Some(importer), Some(target)) = (curr_file, next_file) {
                if blocked.contains(target) || graph.is_erased_vitest_mock_edge(importer, target) {
                    return true;
                }
            }
        }
        curr_file = next_file;
    }
    false
}

fn node_file(node: &NodeId) -> Option<&Path> {
    match node {
        NodeId::File(path) => Some(path.as_ref()),
        NodeId::Symbol { file, .. } => Some(file.as_ref()),
        _ => None,
    }
}
