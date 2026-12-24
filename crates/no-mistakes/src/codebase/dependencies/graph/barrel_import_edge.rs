use super::{BarrelReexportIndex, DepGraph, EdgeKind, FileNode, NodeId};

pub fn is_barrel_import_edge(kind: EdgeKind) -> bool {
    matches!(
        kind,
        EdgeKind::Import
            | EdgeKind::TypeImport
            | EdgeKind::WorkspaceImport
            | EdgeKind::WorkspaceTypeImport
    )
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Reachability {
    /// Ordinary export selection includes type consumers and deferred loads.
    Dependency,
    /// A runtime value can feed an initializer further up the static import chain.
    EagerDependency,
    /// Loading this file runs an affected initializer, even for sibling exports.
    Initialization,
    /// A deferred load can observe initialization when its caller runs.
    Runtime,
}

impl DepGraph {
    pub(super) fn traces_vitest_initialization(&self) -> bool {
        !self
            .selector_import_sites
            .vitest_initialization
            .effectful_files
            .is_empty()
    }

    fn has_effectful_module_body(&self, file: &FileNode) -> bool {
        self.selector_import_sites
            .vitest_initialization
            .effectful_files
            .contains(file)
    }

    fn is_eager_import(&self, importer: &NodeId, loaded: &NodeId, kind: EdgeKind) -> bool {
        match (kind, importer, loaded) {
            (EdgeKind::Import | EdgeKind::VitestSetup(_), NodeId::File(_), NodeId::File(_)) => true,
            (
                EdgeKind::WorkspaceImport
                | EdgeKind::DynamicImport
                | EdgeKind::ConditionalDynamicImport
                | EdgeKind::Resource
                | EdgeKind::AssetImport
                | EdgeKind::Require
                | EdgeKind::ConditionalRequire,
                NodeId::File(importer),
                NodeId::File(loaded),
            ) => self
                .selector_import_sites
                .vitest_initialization
                .eager_imports
                .contains(&(importer.clone(), loaded.clone())),
            _ => false,
        }
    }

    pub(super) fn reverse_import_reach(
        &self,
        reachability: Reachability,
        loaded: &NodeId,
        importer: &NodeId,
        kind: EdgeKind,
    ) -> Option<Reachability> {
        match reachability {
            Reachability::Dependency => {
                (kind != EdgeKind::SymbolImportUnknown).then_some(Reachability::Dependency)
            }
            Reachability::EagerDependency => (self.is_eager_import(importer, loaded, kind)
                || matches!(kind, EdgeKind::SymbolImport | EdgeKind::SymbolReexport))
            .then(|| self.eager_reachability(importer)),
            Reachability::Initialization if self.is_eager_import(importer, loaded, kind) => {
                Some(Reachability::Initialization)
            }
            // Lazy loads can execute the changed initializer, but importing the
            // module that defines the loader does not execute the initializer.
            _ => is_runtime_dependency(kind).then_some(Reachability::Runtime),
        }
    }

    pub(super) fn eager_reachability(&self, node: &NodeId) -> Reachability {
        if matches!(node, NodeId::File(file) if self.has_effectful_module_body(file)) {
            Reachability::Initialization
        } else {
            Reachability::EagerDependency
        }
    }

    pub fn barrel_reexport_index(&self) -> BarrelReexportIndex {
        BarrelReexportIndex::from_graph(self)
    }
}

fn is_runtime_dependency(kind: EdgeKind) -> bool {
    matches!(
        kind,
        EdgeKind::Import
            | EdgeKind::WorkspaceImport
            | EdgeKind::DynamicImport
            | EdgeKind::ConditionalDynamicImport
            | EdgeKind::Resource
            | EdgeKind::AssetImport
            | EdgeKind::Require
            | EdgeKind::ConditionalRequire
            | EdgeKind::SymbolImport
            | EdgeKind::SymbolReexport
            | EdgeKind::VitestSetup(_)
    )
}
