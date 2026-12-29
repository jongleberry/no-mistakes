//! Preloads execute in order. A registration cuts later test calls, but
//! the registering module and its dependencies can still call the original.
use super::mocks::{active, Target};
use super::{BTreeMap, DepGraph, NodeId, Path, PathBuf};
use no_mistakes_core::codebase::dependencies::graph::{
    EdgeKind, ResolvedCallSite, ResolvedCallTarget, TestRuntimeCalls,
};
use no_mistakes_core::fx::FxHashSet;
use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::TestFacts;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Order {
    Before,
    Unknown,
    After,
}

#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Window {
    file: PathBuf,
    direct: BTreeMap<u32, Order>,
    before: Vec<NodeId>,
    uncertain: Vec<NodeId>,
}

impl Window {
    pub(super) fn for_targets(
        graph: &DepGraph,
        preloads: &[PathBuf],
        file: &Path,
        setup: &TestFacts,
        targets: &HashSet<Target>,
        resolve: &dyn Fn(&[String]) -> HashSet<PathBuf>,
    ) -> BTreeMap<Target, Self> {
        let mut windows = BTreeMap::new();
        if targets.is_empty() {
            return windows;
        }
        let roots: Vec<_> = preloads.iter().map(NodeId::file).collect();
        let runtime = Some(graph.test_runtime_overlay());
        let mut early: Vec<_> = graph
            .test_runtime_deps(
                runtime,
                &roots,
                &[EdgeKind::Import, EdgeKind::WorkspaceImport].into(),
                None,
                None,
            )
            .into_iter()
            .map(|entry| entry.node)
            .chain(roots.iter().cloned())
            .collect();
        early.sort();
        early.dedup();
        let uncertain = graph
            .import_sources_with_projection(&roots, None, runtime)
            .iter()
            .map(NodeId::file)
            .filter(|node| early.binary_search(node).is_err())
            .collect();
        // The preload's own calls need their individual execution positions.
        early.retain(|node| node.as_file() != Some(file));
        let base = Self {
            file: file.to_owned(),
            before: early,
            uncertain,
            ..Self::default()
        };
        for path in targets {
            windows.insert(path.clone(), base.clone());
        }
        for site in graph.call_sites_in_file(file) {
            let ResolvedCallTarget::ModuleExport { specifier, .. } = &site.target else {
                continue;
            };
            let positions = positions(setup, specifier, &site.offset);
            for pos in positions {
                let certain = active(setup, pos, false, resolve);
                let possible = active(setup, pos, true, resolve);
                for (path, window) in &mut windows {
                    let order = if certain.as_ref().is_some_and(|paths| paths.contains(path)) {
                        Order::After
                    } else if possible.as_ref().is_none_or(|paths| paths.contains(path)) {
                        Order::Unknown
                    } else {
                        Order::Before
                    };
                    window.record(site, order);
                }
            }
        }
        windows
    }

    fn record(&mut self, site: &ResolvedCallSite, order: Order) {
        self.direct
            .entry(site.offset)
            .and_modify(|old| *old = (*old).min(order))
            .or_insert(order);
        if let Some(node) = &site.target_node {
            match order {
                Order::Before => self.before.push(node.clone()),
                Order::Unknown => self.uncertain.push(node.clone()),
                Order::After => {}
            }
        }
    }

    pub(super) fn project(&self, graph: &DepGraph, calls: &TestRuntimeCalls) -> Projection<'_> {
        Projection {
            window: self,
            before: calls.sources(graph, &self.before),
            uncertain: calls.sources(graph, &self.uncertain),
        }
    }
}

pub(super) struct Projection<'a> {
    window: &'a Window,
    before: FxHashSet<NodeId>,
    uncertain: FxHashSet<NodeId>,
}

impl Projection<'_> {
    pub(super) fn order(&self, site: &ResolvedCallSite, caller: &NodeId) -> Order {
        if self.before.contains(caller) {
            Order::Before
        } else if self.uncertain.contains(caller) {
            Order::Unknown
        } else if site.file == self.window.file {
            self.window.direct[&site.offset]
        } else {
            Order::After
        }
    }
}

pub(super) fn positions<'a>(
    test: &'a TestFacts,
    specifier: &str,
    offset: &'a u32,
) -> impl Iterator<Item = &'a [u32]> {
    // Imported references in immediate helpers carry their actual call
    // positions, which may straddle the registration.
    let mut positions = test
        .bun
        .loader_calls
        .get(specifier)
        .into_iter()
        .flatten()
        .flat_map(|call| &call.positions)
        .filter(move |pos| pos.last() == Some(offset))
        .map(Vec::as_slice)
        .peekable();
    let fallback = positions
        .peek()
        .is_none()
        .then_some(std::slice::from_ref(offset));
    positions.chain(fallback)
}
