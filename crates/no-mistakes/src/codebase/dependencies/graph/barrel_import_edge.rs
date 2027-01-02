use super::{BarrelReexportIndex, DepGraph, EdgeKind, FileNode, NodeId};

/// Whether an edge into a barrel uses only the exports its importer names.
///
/// A rendered component always comes from an import in the same file, so a
/// render edge says no more about the barrel than that import does.
/// `triggers_fallback` keeps both when the named exports are not known.
pub fn selects_barrel_exports(kind: EdgeKind) -> bool {
    matches!(
        kind,
        EdgeKind::Import
            | EdgeKind::TypeImport
            | EdgeKind::WorkspaceImport
            | EdgeKind::WorkspaceTypeImport
            | EdgeKind::ReactRender
    )
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Reachability {
    /// Ordinary export selection includes type consumers and deferred loads.
    Dependency,
    /// The same, past a module that can act while a barrel loads it.
    LoadEffect,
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
            Reachability::Dependency | Reachability::LoadEffect => (kind
                != EdgeKind::SymbolImportUnknown)
                .then(|| self.dependency_reach(reachability, loaded, kind)),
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
            | EdgeKind::PlaywrightProjectDependency
            | EdgeKind::VitestSetup(_)
    )
}

/// Propagate load effects along runtime dependencies. Playwright schedules
/// prerequisite specs separately, so their effects can reach the dependent
/// test even though its module does not load them.
pub(super) fn loads_target(kind: EdgeKind) -> bool {
    kind == EdgeKind::ReactRender || is_runtime_dependency(kind)
}

impl DepGraph {
    /// Whether loading `node` can do more than define its exports. A page that
    /// renders one component of a barrel loads its siblings too, so such a
    /// sibling can change the page. Only graphs that record their inert modules
    /// know this.
    pub(super) fn acts_on_load(&self, node: &NodeId) -> bool {
        let NodeId::File(file) = node else {
            return false;
        };
        self.selector_import_sites
            .inert_modules
            .as_ref()
            .is_some_and(|inert| !inert.contains(file))
    }

    /// How a dependent of `loaded` is reached, once a module on the way can act
    /// while it loads. An edge that loads nothing, such as an HTTP call, ends it.
    pub(super) fn dependency_reach(
        &self,
        reachability: Reachability,
        loaded: &NodeId,
        kind: EdgeKind,
    ) -> Reachability {
        let acts = reachability == Reachability::LoadEffect
            || self.acts_on_load(loaded)
            || matches!(loaded, NodeId::File(file) if self.has_effectful_module_body(file));
        if acts && loads_target(kind) {
            Reachability::LoadEffect
        } else {
            Reachability::Dependency
        }
    }
}
