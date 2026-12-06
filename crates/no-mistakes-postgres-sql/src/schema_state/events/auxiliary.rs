use super::SqlQualifiedName;
use crate::schema_state::SchemaCoverageCategory as Cat;
use sqlparser::ast::{AlterTypeAddValue, AlterTypeRenameValue, CommentObject};

mod routine;
pub use routine::{SqlSchemaCreateFunction, SqlSchemaFunctionRef};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlSchemaAuxiliaryEvent {
    CreateEnum {
        name: SqlQualifiedName,
        values: Vec<String>,
    },
    AddEnumValue {
        name: SqlQualifiedName,
        change: AlterTypeAddValue,
    },
    RenameEnumValue {
        name: SqlQualifiedName,
        change: AlterTypeRenameValue,
    },
    DropType {
        name: SqlQualifiedName,
        if_exists: bool,
        cascade: bool,
    },
    ConditionalEnumMutation {
        name: SqlQualifiedName,
        may_drop: bool,
        cascade: bool,
    },
    ConditionalRoutineMutation {
        target: SqlSchemaFunctionRef,
        replace: bool,
        cascade: bool,
    },
    CreateFunction(SqlSchemaCreateFunction),
    RenameFunction {
        target: SqlSchemaFunctionRef,
        new: SqlQualifiedName,
        conditional: bool,
    },
    DropFunction {
        target: SqlSchemaFunctionRef,
        if_exists: bool,
        cascade: bool,
    },
    Comment {
        object_type: CommentObject,
        name: SqlQualifiedName,
        argument_types: Option<Vec<String>>,
        comment: Option<String>,
    },
}

impl SqlSchemaAuxiliaryEvent {
    pub(crate) fn affected_categories(&self) -> Vec<Cat> {
        match self {
            Self::CreateEnum { .. }
            | Self::AddEnumValue { .. }
            | Self::RenameEnumValue { .. }
            | Self::ConditionalEnumMutation {
                may_drop: false, ..
            } => Vec::new(),
            Self::CreateFunction(_)
            | Self::RenameFunction { .. }
            | Self::ConditionalRoutineMutation { replace: true, .. } => {
                vec![Cat::Triggers]
            }
            Self::DropFunction { .. }
            | Self::ConditionalRoutineMutation { .. }
            | Self::DropType { .. }
            | Self::ConditionalEnumMutation { may_drop: true, .. } => Cat::ALL.to_vec(),
            Self::Comment { .. } => vec![Cat::Columns],
        }
    }
}
