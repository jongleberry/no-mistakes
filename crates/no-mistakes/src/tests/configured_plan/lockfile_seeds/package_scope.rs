use super::{DepGraph, NodeId, Path, PathBuf, WorkspaceMap};
use crate::tests::plan::path_confidence;
use crate::tests::prepared_plan::LockfileChangedPackage;
use no_mistakes::codebase::dependencies::graph::EdgeKind;
use std::collections::{hash_map::Entry, HashMap};

mod subpaths;
pub(in crate::tests) use subpaths::PackageSubpaths;

impl PackageSubpaths {
    pub(in crate::tests) fn start_nodes(
        &self,
        graph: &DepGraph,
        change: &LockfileChangedPackage,
        workspace_map: &WorkspaceMap,
        one_search: bool,
    ) -> Vec<ScopedImporterStart> {
        if let crate::tests::prepared_plan::ResolutionChange::Directory(dir) =
            &change.resolution_change
        {
            // Starting at the entry file would also select unrelated imports of that file.
            let manifest = NodeId::file(dir.join("package.json"));
            let starts = self
                .directory_importers(dir)
                .map(|(node, kind)| StartEntry {
                    node: node.clone(),
                    prefix: Some((manifest.clone(), *kind)),
                });
            return importer_starts(starts, one_search);
        }
        if let Some(nodes) = self.native.nodes(change) {
            let starts = nodes.iter().cloned().map(StartEntry::direct);
            return importer_starts(starts, one_search);
        }
        let package_name = &change.package_name;
        let manifest_scopes = &change.manifest_scope;
        let exact = NodeId::module(package_name.to_string());
        let named = graph.has_reverse_node(&exact).then_some(exact).or_else(|| {
            workspace_map
                .resolve_package(package_name)
                .cloned()
                .map(NodeId::file)
        });
        let subpaths = self.nodes(change);
        let starts = named
            .iter()
            .chain(subpaths)
            .flat_map(|node| scoped_importer_entries(graph, node, manifest_scopes, workspace_map));
        importer_starts(starts, one_search)
    }
}

fn importer_starts(
    starts: impl Iterator<Item = StartEntry>,
    one_search: bool,
) -> Vec<ScopedImporterStart> {
    let starts = strongest_per_node(starts);
    if one_search {
        as_one_search(starts)
    } else {
        starts.into_iter().map(StartEntry::into_start).collect()
    }
}

/// One search per start kind gives each test one reason per bumped package.
/// Symbol-node graphs keep one search per module so no direct hit is dropped.
fn as_one_search(starts: Vec<StartEntry>) -> Vec<ScopedImporterStart> {
    let mut modules = Vec::new();
    let mut prefixed = Vec::new();
    let mut others = Vec::new();
    for entry in starts {
        match (entry.prefix, entry.node) {
            (Some((package, kind)), node) => prefixed.push((package, node, kind)),
            (None, node @ NodeId::Module(_)) => modules.push(node),
            (None, node) => others.push(ScopedImporterStart::Direct(vec![node])),
        }
    }
    if !modules.is_empty() {
        others.push(ScopedImporterStart::Direct(modules));
    }
    if !prefixed.is_empty() {
        others.push(ScopedImporterStart::Prefixed(prefixed));
    }
    others
}

/// Each start keeps its highest-confidence entry edge per node.
fn strongest_per_node(starts: impl Iterator<Item = StartEntry>) -> Vec<StartEntry> {
    let confidence = |start: &StartEntry| {
        path_confidence(
            start
                .prefix
                .as_ref()
                .map_or(&[], |(_, kind)| std::slice::from_ref(kind)),
        )
    };
    let mut kept: Vec<StartEntry> = Vec::new();
    let mut positions: HashMap<NodeId, usize> = HashMap::new();
    for start in starts {
        match positions.entry(start.node.clone()) {
            Entry::Vacant(entry) => {
                entry.insert(kept.len());
                kept.push(start);
            }
            Entry::Occupied(entry) => {
                let current = &mut kept[*entry.get()];
                if confidence(&start) > confidence(current) {
                    *current = start;
                }
            }
        }
    }
    kept
}

struct StartEntry {
    node: NodeId,
    prefix: Option<(NodeId, EdgeKind)>,
}

impl StartEntry {
    fn direct(node: NodeId) -> Self {
        Self { node, prefix: None }
    }

    fn into_start(self) -> ScopedImporterStart {
        match self.prefix {
            Some((package, kind)) => {
                ScopedImporterStart::Prefixed(vec![(package, self.node, kind)])
            }
            None => ScopedImporterStart::Direct(vec![self.node]),
        }
    }
}

#[derive(PartialEq, Eq, Hash)]
pub(in crate::tests) enum ScopedImporterStart {
    Direct(Vec<NodeId>),
    Prefixed(Vec<(NodeId, NodeId, EdgeKind)>),
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(in crate::tests) fn scoped_importer_start_nodes(
    graph: &DepGraph,
    package: &NodeId,
    manifest_scopes: &[PathBuf],
    workspace_map: &WorkspaceMap,
) -> Vec<ScopedImporterStart> {
    scoped_importer_entries(graph, package, manifest_scopes, workspace_map)
        .into_iter()
        .map(StartEntry::into_start)
        .collect()
}

fn scoped_importer_entries(
    graph: &DepGraph,
    package: &NodeId,
    manifest_scopes: &[PathBuf],
    workspace_map: &WorkspaceMap,
) -> Vec<StartEntry> {
    if manifest_scopes.is_empty() {
        return vec![StartEntry::direct(package.clone())];
    }
    graph
        .dependents_of_node(package)
        .into_iter()
        .flatten()
        .filter_map(|(node, kind)| {
            node.as_file()
                .filter(|path| {
                    manifest_scopes
                        .iter()
                        .any(|manifest| importer_belongs_to_manifest(path, manifest, workspace_map))
                })
                .map(|_| StartEntry {
                    node: node.clone(),
                    prefix: Some((package.clone(), *kind)),
                })
        })
        .collect()
}

fn importer_belongs_to_manifest(
    importer: &Path,
    manifest: &Path,
    workspace_map: &WorkspaceMap,
) -> bool {
    let owner = manifest
        .parent()
        .expect("package manifest has a parent directory");
    let nearest_workspace = workspace_map
        .packages
        .iter()
        .filter(|package| importer.starts_with(&package.dir))
        .max_by_key(|package| package.dir.components().count());
    nearest_workspace.map_or_else(
        || importer.starts_with(owner),
        |package| package.dir == owner,
    )
}
