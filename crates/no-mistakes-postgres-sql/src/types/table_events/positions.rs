use super::{SqlCreationNamespace, SqlTableSchemaEvent};

impl SqlTableSchemaEvent {
    pub fn search_path(&self) -> Option<&SqlCreationNamespace> {
        match self {
            Self::Create { .. } => None,
            Self::AddColumn { search_path, .. }
            | Self::DropColumn { search_path, .. }
            | Self::SetSchema { search_path, .. }
            | Self::Drop { search_path, .. } => search_path.as_ref(),
        }
    }

    pub fn source_order(&self) -> &[usize] {
        match self {
            Self::Create { source_order, .. }
            | Self::AddColumn { source_order, .. }
            | Self::DropColumn { source_order, .. }
            | Self::SetSchema { source_order, .. }
            | Self::Drop { source_order, .. } => source_order,
        }
    }
}
