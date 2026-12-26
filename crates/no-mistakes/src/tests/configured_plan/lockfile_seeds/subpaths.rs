use super::{DepGraph, EdgeKind, LockfileChangedPackage, NodeId};
use crate::tests::prepared_plan::ResolutionChange;
use no_mistakes::codebase::ts_resolver::{
    alternate_node_builtin_specifier, relative_import_directory, specifier_reads_config,
    ScopedImportResolver,
};
use no_mistakes::codebase::workspace_resolution::package_name_and_subpath;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

type DirectoryImporters = HashMap<PathBuf, BTreeSet<(NodeId, EdgeKind)>>;
type Targets = HashMap<String, BTreeSet<NodeId>>;

pub(in crate::tests) struct PackageSubpaths {
    modules: Targets,
    files: Targets,
    directories: DirectoryImporters,
}

impl PackageSubpaths {
    pub(in crate::tests) fn of(
        graph: &DepGraph,
        prepared: &crate::tests::prepared_plan::PreparedTestPlanRequest,
        changes: &[LockfileChangedPackage],
    ) -> Self {
        let mut modules = Targets::new();
        let mut files = Targets::new();
        let mut directories = DirectoryImporters::new();
        for change in changes {
            if let ResolutionChange::Directory(dir) = &change.resolution_change {
                directories.entry(dir.clone()).or_default();
                continue;
            }
            modules.entry(change.package_name.clone()).or_default();
            if matches!(change.resolution_change, ResolutionChange::Named) {
                files.entry(change.package_name.clone()).or_default();
            }
        }
        if !modules.is_empty() {
            for (node, specifier) in graph.imported_modules() {
                // assert/strict belongs to Node, not the npm package.
                if alternate_node_builtin_specifier(specifier).is_none() {
                    record(&mut modules, specifier, || node.clone());
                }
            }
        }
        // A resolved subpath has a file edge and may never touch the root entry.
        if !files.is_empty() || !directories.is_empty() {
            let mapping = (!directories.is_empty())
                .then(|| ScopedImportResolver::unbounded(&prepared.tsconfig_catalog));
            for (importer, imports) in graph.import_resolutions(mapping.is_some()) {
                for (specifier, target, kind) in imports {
                    if let Some(resolver) = &mapping {
                        let sources = prepared.source_store();
                        let relative = relative_import_directory(
                            importer,
                            specifier,
                            target,
                            sources,
                            |dir| directories.contains_key(dir),
                        );
                        let mut record_dir = |dir: &std::path::Path| {
                            if let Some(consumers) = directories.get_mut(dir) {
                                consumers.insert((
                                    NodeId::file(importer),
                                    crate::codebase::dependencies::graph::import_kind_edge(kind),
                                ));
                            }
                        };
                        if let Some(dir) = relative {
                            record_dir(&dir);
                        } else if specifier_reads_config(specifier) {
                            resolver.visit_mapped_directories(
                                importer, specifier, target, sources, record_dir,
                            );
                        }
                    }
                    if let Some(path) = target {
                        record(&mut files, specifier, || NodeId::file(path));
                    }
                }
            }
        }
        Self {
            modules,
            files,
            directories,
        }
    }

    pub(super) fn directory_importers(
        &self,
        dir: &std::path::Path,
    ) -> impl Iterator<Item = &(NodeId, EdgeKind)> {
        self.directories.get(dir).into_iter().flatten()
    }

    pub(super) fn nodes(&self, change: &LockfileChangedPackage) -> impl Iterator<Item = &NodeId> {
        let modules = self.modules.get(&change.package_name);
        let files = self
            .files
            .get(&change.package_name)
            .filter(|_| matches!(change.resolution_change, ResolutionChange::Named));
        modules.into_iter().chain(files).flatten()
    }
}

fn record(targets: &mut Targets, specifier: &str, node: impl FnOnce() -> NodeId) {
    if let Some((package, Some(_))) = package_name_and_subpath(specifier) {
        if let Some(nodes) = targets.get_mut(&package) {
            nodes.insert(node());
        }
    }
}
