use super::{slash_node_name, DepGraph, NodeId, Path, PathBuf, WorkspaceMap};
use crate::tests::plan::path_confidence;
use crate::tests::prepared_plan::LockfileChangedPackage;
use no_mistakes::codebase::dependencies::graph::EdgeKind;
use no_mistakes::codebase::ts_resolver::alternate_node_builtin_specifier;
use no_mistakes::codebase::workspace_resolution::package_name_and_subpath;
use std::collections::hash_map::Entry;
use std::collections::HashMap;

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
        let named = if graph.has_reverse_node(&exact) {
            Some(exact)
        } else {
            let entry = workspace_map.resolve_package(package_name);
            entry.map(|entry| NodeId::file(entry.clone()))
        };
        let subpaths = self.0.get(package_name).into_iter().flatten();
        let starts = named.iter().chain(subpaths).flat_map(|node| {
            scoped_importer_start_nodes(graph, node, manifest_scopes, workspace_map)
        });
        let starts = strongest_per_node(starts);
        if one_search {
            as_one_module(starts)
        } else {
            starts
        }
    }
}

/// Without manifest scopes, every imported module of a package is a start.
/// One search covers them all, so a test gets one reason for the package.
/// A graph with symbol nodes keeps one search and reason per module: there a
/// file first reached through its own symbol passes on only some dependents,
/// and one search would drop those that another module reaches directly.
fn as_one_module(starts: Vec<ScopedImporterStart>) -> Vec<ScopedImporterStart> {
    let (modules, mut others): (Vec<_>, Vec<_>) = starts
        .into_iter()
        .partition(|start| matches!(start.nodes[0], NodeId::Module(_)));
    let nodes: Vec<NodeId> = modules.into_iter().flat_map(|start| start.nodes).collect();
    if !nodes.is_empty() {
        others.push(ScopedImporterStart {
            nodes,
            prefix: None,
        });
    }
    others
}

/// Each start is traced on its own, so a file that imports many subpaths of one
/// package starts once, from its import with the highest confidence.
fn strongest_per_node(
    starts: impl Iterator<Item = ScopedImporterStart>,
) -> Vec<ScopedImporterStart> {
    let confidence = |start: &ScopedImporterStart| {
        path_confidence(
            start
                .prefix
                .as_ref()
                .map_or(&[], |(_, kind)| std::slice::from_ref(kind)),
        )
    };
    let mut kept: Vec<ScopedImporterStart> = Vec::new();
    let mut positions: HashMap<NodeId, usize> = HashMap::new();
    for start in starts {
        match positions.entry(start.nodes[0].clone()) {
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

pub(in crate::tests) struct ScopedImporterStart {
    /// The starts of one search. Never empty.
    pub(in crate::tests) nodes: Vec<NodeId>,
    prefix: Option<(NodeId, EdgeKind)>,
}

impl ScopedImporterStart {
    /// The file the search starts in, which can itself be a test.
    pub(in crate::tests) fn file(&self) -> Option<&Path> {
        self.nodes[0].as_file()
    }
}

pub(in crate::tests) fn scoped_importer_start_nodes(
    graph: &DepGraph,
    package: &NodeId,
    manifest_scopes: &[PathBuf],
    workspace_map: &WorkspaceMap,
) -> Vec<ScopedImporterStart> {
    if manifest_scopes.is_empty() {
        return vec![ScopedImporterStart {
            nodes: vec![package.clone()],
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
                .map(|_| ScopedImporterStart {
                    nodes: vec![node.clone()],
                    prefix: Some((package.clone(), *kind)),
                })
        })
        .collect()
}

pub(in crate::tests) fn prefix_package_path(
    root: &Path,
    start: &ScopedImporterStart,
    mut path: Vec<String>,
    mut edges: Vec<EdgeKind>,
) -> (Vec<String>, Vec<EdgeKind>) {
    if path.is_empty() {
        path.push(slash_node_name(&start.nodes[0], root));
    }
    if let Some((package, kind)) = &start.prefix {
        path.insert(0, slash_node_name(package, root));
        edges.insert(0, *kind);
    }
    (path, edges)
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
