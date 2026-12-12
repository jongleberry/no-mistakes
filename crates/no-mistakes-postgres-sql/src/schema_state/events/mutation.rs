use super::SqlQualifiedName;
use crate::schema_state::model::SchemaCoverageCategory as Cat;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlSchemaTableMutation {
    SetColumnType {
        column: String,
        data_type: String,
        type_name: Option<SqlQualifiedName>,
        catalog_array: Option<String>,
    },
    DropColumns {
        columns: Vec<String>,
        if_exists: bool,
        cascade: bool,
    },
    RenameColumn {
        old: String,
        new: String,
    },
    RenameTable {
        new: String,
    },
    MoveForeignTable {
        schema: String,
        conditional: bool,
    },
    DropConstraint {
        name: String,
        if_exists: bool,
        cascade: bool,
    },
    AddConstraintUsingIndex {
        name: Option<String>,
        index: String,
        primary: bool,
        deferrable: bool,
    },
    RenameConstraint {
        old: String,
        new: String,
    },
    AttachPartition {
        partition: SqlQualifiedName,
        default: bool,
        conditional: bool,
    },
    DetachPartition {
        partition: SqlQualifiedName,
        conditional: bool,
    },
    Inherit {
        parent: SqlQualifiedName,
    },
    NoInherit {
        parent: SqlQualifiedName,
    },
}

impl SqlSchemaTableMutation {
    pub(crate) fn affected_categories(&self) -> Vec<Cat> {
        match self {
            Self::SetColumnType { .. } => vec![Cat::Columns, Cat::Indexes],
            Self::DropColumns { .. } => vec![
                Cat::Columns,
                Cat::Constraints,
                Cat::Indexes,
                Cat::Triggers,
                Cat::Rls,
            ],
            Self::RenameColumn { .. } => vec![
                Cat::Columns,
                Cat::Constraints,
                Cat::Indexes,
                Cat::Triggers,
                Cat::Rls,
                Cat::Partitions,
            ],
            Self::AddConstraintUsingIndex { primary: true, .. } => {
                vec![Cat::Columns, Cat::Constraints, Cat::Indexes]
            }
            Self::DropConstraint { .. }
            | Self::RenameConstraint { .. }
            | Self::AddConstraintUsingIndex { primary: false, .. } => {
                vec![Cat::Constraints, Cat::Indexes]
            }
            Self::AttachPartition { .. } | Self::DetachPartition { .. } => {
                vec![
                    Cat::Partitions,
                    Cat::Columns,
                    Cat::Constraints,
                    Cat::Indexes,
                    Cat::Triggers,
                ]
            }
            Self::Inherit { .. } | Self::NoInherit { .. } => {
                vec![Cat::Partitions, Cat::Columns, Cat::Constraints]
            }
            Self::RenameTable { .. } | Self::MoveForeignTable { .. } => Cat::ALL.to_vec(),
        }
    }

    pub(crate) fn other_relation(&self) -> Option<&SqlQualifiedName> {
        match self {
            Self::AttachPartition { partition, .. } | Self::DetachPartition { partition, .. } => {
                Some(partition)
            }
            Self::Inherit { parent } | Self::NoInherit { parent } => Some(parent),
            _ => None,
        }
    }

    pub(crate) fn may_change_incoming_foreign_keys(&self) -> bool {
        matches!(
            self,
            Self::DropConstraint { cascade: true, .. }
                | Self::DropColumns { cascade: true, .. }
                | Self::RenameColumn { .. }
                | Self::RenameTable { .. }
        )
    }
}

#[cfg(test)]
mod tests;
