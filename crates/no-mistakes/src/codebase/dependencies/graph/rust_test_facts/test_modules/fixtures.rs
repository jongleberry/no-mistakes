use super::super::modules::Modules;
use super::super::{Edge, EdgeKind, NodeId, PathInterner, RustTestFacts};
use crate::fx::{fx_map, FxHashMap, PathSet};
use index::{build_fixture_indexes, resolve_fixture_spec, FixtureIndex};
use std::path::{Path, PathBuf};

pub(crate) mod demand;
mod index;
mod reachability;

// Deferred readers outlive the graph builder. Keep the original inventory and
// link map alive without copying their paths or changing resolution precedence.
#[expect(clippy::mem_forget, reason = "self_cell disarms its drop guard")]
mod shared {
    use super::FixtureResolution;
    use crate::codebase::dependencies::graph::LinkedInputs;
    use std::{path::PathBuf, sync::Arc};

    type Inventory = (Arc<Vec<PathBuf>>, Option<Arc<LinkedInputs>>);
    self_cell::self_cell! {
        pub(super) struct SharedResolution {
            owner: Inventory,
            #[covariant]
            dependent: FixtureResolution,
        }
    }
}

struct FixtureResolution<'a> {
    index: FixtureIndex<'a>,
    all_files: FxHashMap<&'a Path, ()>,
}

impl<'a> FixtureResolution<'a> {
    fn new(
        root: &Path,
        files: &'a [PathBuf],
        links: Option<&'a crate::codebase::dependencies::graph::LinkedInputs>,
    ) -> Self {
        if let Some(observer) = crate::diagnostics::current() {
            observer.increment("rust.fixture_indexes", 1);
        }
        Self {
            index: build_fixture_indexes(root, files, links),
            all_files: files.iter().map(|p| (p.as_path(), ())).collect(),
        }
    }

    fn resolve<'b>(
        &'b self,
        file: &Path,
        owner: &Path,
        spec: &str,
    ) -> impl Iterator<Item = &'b Path> + 'b {
        resolve_fixture_spec(file, owner, spec, &self.index, &self.all_files)
    }
}

pub(super) fn emit_special_rust_edges(
    facts: &mut RustTestFacts,
    modules: &Modules<'_>,
    inventory: super::FixtureInventory<'_>,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
    defer_fixtures: bool,
) -> FxHashMap<PathBuf, PathSet> {
    let harness_containers = &facts.harness_containers;
    for (includer, included) in modules.includes() {
        if !harness_containers.contains(includer.file) && !harness_containers.contains(*included) {
            edges.push((
                NodeId::file_in(interner, includer.file),
                NodeId::file_in(interner, included),
                EdgeKind::RustUse,
            ));
        }
        edges.push((
            NodeId::file_in(interner, included),
            NodeId::file_in(interner, includer.file),
            EdgeKind::RustUse,
        ));
    }

    let (root, files) = (inventory.root, inventory.files);
    let ordinary = modules
        .inventory
        .iter()
        .map(|(&file, &(owner, parsed))| (file, owner, &parsed.fixture_refs));
    // Fragment strings are always repo-relative, so they need no manifest base.
    let literals = inventory
        .fragments
        .iter()
        .map(|(file, refs)| (file.as_path(), root, refs));
    // Multi-package sources are outside modules.inventory. Resolve their
    // manifest-relative reads from each compiling package.
    let shared = facts
        .target_owners
        .shared_includes
        .iter()
        .flat_map(|source| {
            source
                .owners
                .iter()
                .map(move |owner| (source.file.as_path(), owner.as_path(), &source.fixture_refs))
        });
    let mut readers = ordinary
        .chain(shared)
        .chain(literals)
        .filter(|(_, _, refs)| !refs.is_empty())
        .peekable();
    let mut possible: FxHashMap<PathBuf, PathSet> = fx_map();
    let product_reads = modules.inventory.iter().any(|(&file, &(_, parsed))| {
        facts.compiled.product.contains(file) && !parsed.fixture_refs.is_empty()
    });
    if readers.peek().is_none() && !facts.compiled.has_build_readers() && !product_reads {
        return possible;
    }
    let links = inventory.links.map(AsRef::as_ref);
    let resolution = product_reads.then(|| {
        shared::SharedResolution::new(
            (files.clone(), inventory.links.cloned()),
            |(files, links)| FixtureResolution::new(root, files, links.as_deref()),
        )
    });
    if let Some(shared) = &resolution {
        let resolution = shared.borrow_dependent();
        facts
            .compiled
            .record_product_reads(modules, root, links, |file, owner, spec| {
                resolution.resolve(file, owner, spec)
            });
    }
    if defer_fixtures {
        facts.deferred_fixture_readers = Some(demand::DeferredFixtureReaders::from_iter(
            resolution,
            readers.map(|(file, owner, refs)| (file, owner, refs.as_slice())),
        ));
        return possible;
    }
    let local;
    let resolution = if let Some(shared) = &resolution {
        shared.borrow_dependent()
    } else {
        local = FixtureResolution::new(root, files, links);
        &local
    };
    let index = &resolution.index;
    let all_file_set = &resolution.all_files;
    let mut endpoints = fx_map();
    for (file, owner, refs) in readers {
        let mut computed = crate::fx::FxHashSet::default();
        let mut confirmed = crate::fx::FxHashSet::default();
        for spec in refs {
            let (spec, targets) = match spec.strip_prefix("computed:") {
                Some(prefix) => (prefix, &mut computed),
                None => (spec.as_str(), &mut confirmed),
            };
            for target in resolve_fixture_spec(file, owner, spec, index, all_file_set) {
                targets.insert(target);
            }
        }
        let reader = intern_file(interner, file);
        for &target in computed.union(&confirmed) {
            let endpoint = endpoints
                .entry(target)
                .or_insert_with(|| intern_file(interner, target));
            edges.push((reader.clone(), endpoint.clone(), EdgeKind::Resource));
        }
        // Only an exact edge from this same reader supersedes its prefix.
        for target in computed.difference(&confirmed) {
            possible
                .entry((*target).to_path_buf())
                .or_default()
                .insert(file.to_path_buf());
        }
    }
    facts.compiled.record_build_resources(|file, owner, spec| {
        resolve_fixture_spec(file, owner, spec, index, all_file_set)
    });
    possible
}

fn intern_file(interner: &PathInterner, path: &Path) -> NodeId {
    if let Some(observer) = crate::diagnostics::current() {
        observer.increment("rust.fixture_file_interns", 1);
    }
    NodeId::file_in(interner, path)
}
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
