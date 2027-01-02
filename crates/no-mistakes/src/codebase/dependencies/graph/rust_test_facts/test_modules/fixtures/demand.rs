use super::reachability::expand_reverse_reachable;
use super::{
    intern_file, shared::SharedResolution, Edge, EdgeKind, FixtureResolution, NodeId, PathInterner,
};
use crate::codebase::dependencies::graph::DepGraph;
use crate::fx::{fx_map, FxHashMap, FxHashSet, PathSet};
use std::path::{Path, PathBuf};

/// Seeds from which reverse graph reachability determines which Rust fixture
/// files can affect the current query.
#[derive(Debug, Default)]
#[doc(hidden)]
pub struct RustFixtureSeeds {
    #[doc(hidden)]
    pub nodes: Vec<NodeId>,
}

/// Compact per-reader fixture specs retained when full fixture expansion is
/// deferred until the non-fixture graph is available for demand pruning.
#[derive(Default)]
pub(crate) struct DeferredFixtureReaders {
    resolution: Option<SharedResolution>,
    pub(in super::super) missing: Vec<Edge>,
    pub(in super::super) stand_ins: Vec<Edge>,
    pub(super) readers: Vec<(PathBuf, PathBuf, Vec<String>)>,
}

impl DeferredFixtureReaders {
    pub(super) fn from_iter<'a>(
        resolution: Option<SharedResolution>,
        readers: impl Iterator<Item = (&'a Path, &'a Path, &'a [String])>,
    ) -> Self {
        Self {
            resolution,
            missing: Vec::new(),
            stand_ins: Vec::new(),
            readers: readers
                .map(|(file, owner, refs)| (file.to_path_buf(), owner.to_path_buf(), refs.to_vec()))
                .collect(),
        }
    }
}

#[doc(hidden)]
pub fn materialize_rust_fixture_edges(
    graph: &mut DepGraph,
    root: &Path,
    all_files: &[PathBuf],
    demand: &RustFixtureSeeds,
    sources: &crate::codebase::ts_source::SourceStore,
    interner: &PathInterner,
) {
    let Some(deferred) = graph.rust_test_facts.deferred_fixture_readers.take() else {
        return;
    };
    let has_build_readers = graph.rust_test_facts.compiled.has_build_readers();

    let mut frontier = demand.nodes.clone();
    // Follow possible dependents before dispatch decides their parent edges.
    frontier.extend(deferred.stand_ins.iter().map(|(child, _, _)| child.clone()));
    // Unchanged benchmarks can supply dispatch or opaque reader facts too.
    frontier.extend(
        graph
            .rust_test_facts
            .bench_only_files
            .iter()
            .map(|file| NodeId::file_in(interner, file)),
    );
    // Unreadable Markdown pages warn when any dependent (including a Rust fixture reader) exists.
    for (page, _) in crate::codebase::dependencies::graph::unread_markdown_pages(
        all_files.iter().map(PathBuf::as_path),
        sources,
    ) {
        frontier.push(NodeId::file(page));
    }
    let mut visited = FxHashSet::default();
    let mut reachable = PathSet::default();
    expand_reverse_reachable(graph, frontier, &mut visited, &mut reachable);

    // Resolve with the same precedence as eager expansion. A local exact or
    // directory hit blocks suffix fallback even when the local file is unreachable.
    let local;
    let resolution = if let Some(shared) = &deferred.resolution {
        shared.borrow_dependent()
    } else {
        local =
            FixtureResolution::new(root, all_files, sources.plan_links.get().map(AsRef::as_ref));
        &local
    };
    let mut processed = PathSet::default();
    let mut endpoints: FxHashMap<PathBuf, NodeId> = fx_map();
    let mut new_edges: Vec<Edge> = Vec::new();

    loop {
        let mut next_frontier = Vec::new();
        let mut round = FixtureRound::default();
        for (file, owner, refs) in &deferred.readers {
            let mut computed = FxHashSet::default();
            let mut confirmed = FxHashSet::default();
            for spec in refs {
                let (spec, targets) = match spec.strip_prefix("computed:") {
                    Some(prefix) => (prefix, &mut computed),
                    None => (spec.as_str(), &mut confirmed),
                };
                let hits = round.resolve(file, owner, spec, || {
                    resolution.resolve(file, owner, spec).filter(|target| {
                        reachable.contains(*target) && !processed.contains(*target)
                    })
                });
                targets.extend(hits.iter().copied());
            }
            if computed.is_empty() && confirmed.is_empty() {
                continue;
            }
            let reader = intern_file(interner, file);
            for &target in computed.union(&confirmed) {
                let endpoint = endpoints
                    .entry(target.to_path_buf())
                    .or_insert_with(|| intern_file(interner, target));
                new_edges.push((reader.clone(), endpoint.clone(), EdgeKind::Resource));
            }
            for target in computed.difference(&confirmed) {
                graph
                    .rust_test_facts
                    .computed_fixture_readers
                    .entry((*target).to_path_buf())
                    .or_default()
                    .insert(file.clone());
            }
            if !reachable.contains(file.as_path()) {
                next_frontier.push(reader);
            }
        }
        if next_frontier.is_empty() {
            break;
        }
        processed.clone_from(&reachable);
        expand_reverse_reachable(graph, next_frontier, &mut visited, &mut reachable);
    }

    if has_build_readers {
        graph
            .rust_test_facts
            .compiled
            .record_build_resources(|file, owner, spec| {
                resolution
                    .resolve(file, owner, spec)
                    .filter(|target| reachable.contains(*target))
            });
    }

    super::super::benches::finish(&mut graph.rust_test_facts, &deferred.missing, &new_edges);
    new_edges.extend(deferred.stand_ins.into_iter().filter(|(child, _, _)| {
        child
            .as_file()
            .is_some_and(|file| !graph.rust_test_facts.runs_no_test(file))
    }));
    if !new_edges.is_empty() {
        graph.append_canonical_edges(new_edges);
    }
}

type FixtureKey<'a> = (&'a str, Option<&'a std::ffi::OsStr>);

/// Each reader sees the same newly reachable files until the frontier advances.
/// Recompute then, including for specs with no matches in this round.
#[derive(Default)]
pub(super) struct FixtureRound<'a> {
    hits: FxHashMap<FixtureKey<'a>, Vec<&'a Path>>,
}

impl<'a> FixtureRound<'a> {
    pub(super) fn resolve<I: Iterator<Item = &'a Path>>(
        &mut self,
        file: &'a Path,
        owner: &'a Path,
        spec: &'a str,
        resolve: impl FnOnce() -> I,
    ) -> &[&'a Path] {
        // Repository suffixes ignore the reader. Relative references must
        // keep their own base, including its exact filesystem spelling.
        let base = if spec.starts_with("repo:") {
            None
        } else if spec.starts_with("manifest:") {
            Some(owner.as_os_str())
        } else {
            Some(file.as_os_str())
        };
        self.hits
            .entry((spec, base))
            .or_insert_with(|| resolve().collect())
    }
}
