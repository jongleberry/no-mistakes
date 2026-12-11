use super::{BarrelReexportIndex, DepGraph, EdgeKind, FileNode};

pub(super) fn is_runtime_barrel_import(kind: EdgeKind) -> bool {
    matches!(kind, EdgeKind::Import | EdgeKind::WorkspaceImport)
}

pub fn is_barrel_import_edge(kind: EdgeKind) -> bool {
    matches!(
        kind,
        EdgeKind::Import
            | EdgeKind::TypeImport
            | EdgeKind::WorkspaceImport
            | EdgeKind::WorkspaceTypeImport
    )
}

impl DepGraph {
    pub(super) fn is_barrel_initialization_edge(
        &self,
        barrel: &FileNode,
        loaded: &FileNode,
        kind: EdgeKind,
    ) -> bool {
        let imports = &self.selector_import_sites.initializing_barrel_imports;
        !imports.is_empty()
            && is_runtime_barrel_import(kind)
            && imports.contains(&(barrel.clone(), loaded.clone()))
    }

    pub fn barrel_reexport_index(&self) -> BarrelReexportIndex {
        BarrelReexportIndex::from_graph(self)
    }
}
