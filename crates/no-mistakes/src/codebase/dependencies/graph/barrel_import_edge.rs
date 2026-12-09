use super::{BarrelReexportIndex, DepGraph, EdgeKind};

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
    pub fn barrel_reexport_index(&self) -> BarrelReexportIndex {
        BarrelReexportIndex::from_graph(self)
    }
}
