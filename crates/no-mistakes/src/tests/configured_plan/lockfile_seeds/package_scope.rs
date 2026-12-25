use super::{DepGraph, NodeId, Path, PathBuf, WorkspaceMap};
use crate::tests::plan::path_confidence;
use crate::tests::prepared_plan::LockfileChangedPackage;
use no_mistakes::codebase::dependencies::graph::EdgeKind;
use no_mistakes::codebase::ts_resolver::alternate_node_builtin_specifier;
use no_mistakes::codebase::workspace_resolution::package_name_and_subpath;
use std::collections::{hash_map::Entry, HashMap};

/// Subpath imports of the changed packages, such as `zod/v4` for `zod`.
/// The graph names a module node after the whole specifier.
pub(in crate::tests) struct PackageSubpaths(HashMap<String, Vec<NodeId>>);

impl PackageSubpaths {
    pub(in crate::tests) fn of(graph: &DepGraph, changes: &[LockfileChangedPackage]) -> Self {
        let mut packages: HashMap<String, Vec<NodeId>> = changes
            .iter()
            .map(|change| (change.package_name.clone(), Vec::new()))
            .collect();
        if packages.is_empty() {
            return Self(packages);
        }
        for (node, specifier) in graph.imported_modules() {
            if let Some((package, Some(_))) = package_name_and_subpath(specifier) {
                if let Some(nodes) = packages.get_mut(&package) {
                    // `assert/strict` is Node's own module, not the npm package.
                    if alternate_node_builtin_specifier(specifier).is_none() {
                        nodes.push(node.clone());
                    }
                }
            }
        }
        packages.values_mut().for_each(|nodes| nodes.sort());
        Self(packages)
    }

    /// Where to start tracing a changed package: its imports, or the entry of a
    /// workspace package that nothing imports by name. Empty means untraceable.
    pub(in crate::tests) fn start_nodes(
        &self,
        graph: &DepGraph,
        package_name: &str,
        manifest_scopes: &[PathBuf],
        workspace_map: &WorkspaceMap,
        one_search: bool,
    ) -> Vec<ScopedImporterStart> {
        let exact = NodeId::module(package_name.to_string());
        let named = graph.has_reverse_node(&exact).then_some(exact).or_else(|| {
            workspace_map
                .resolve_package(package_name)
                .cloned()
                .map(NodeId::file)
        });
        let subpaths = self.0.get(package_name).into_iter().flatten();
        let starts = named
            .iter()
            .chain(subpaths)
            .flat_map(|node| scoped_importer_entries(graph, node, manifest_scopes, workspace_map));
        let starts = strongest_per_node(starts);
        if one_search {
            as_one_search(starts)
        } else {
            starts.into_iter().map(StartEntry::into_start).collect()
        }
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
    fn into_start(self) -> ScopedImporterStart {
        match self.prefix {
            Some((package, kind)) => {
                ScopedImporterStart::Prefixed(vec![(package, self.node, kind)])
            }
            None => ScopedImporterStart::Direct(vec![self.node]),
        }
    }
}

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
        return vec![StartEntry {
            node: package.clone(),
            prefix: None,
        }];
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
