use super::SqlQualifiedName;
use crate::schema_state::SchemaCoverageCategory as Cat;
use sqlparser::ast::{AlterTypeAddValue, AlterTypeRenameValue, CommentObject};

mod relation;
mod routine;
pub use relation::{SqlSchemaCreatePolicy, SqlSchemaCreateTrigger, SqlSchemaRelationObject};
pub use routine::{SqlSchemaCreateFunction, SqlSchemaFunctionRef};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaCreateView {
    pub name: SqlQualifiedName,
    pub query: Box<sqlparser::ast::Query>,
    pub column_aliases: Vec<sqlparser::ast::Ident>,
    pub relations: Vec<SqlQualifiedName>,
    pub functions: Vec<SqlSchemaFunctionRef>,
    pub dependencies_complete: bool,
    pub materialized: bool,
    pub temporary: bool,
    pub replace: bool,
    pub if_not_exists: bool,
    pub conditional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlSchemaAuxiliaryEvent {
    CreateView(SqlSchemaCreateView),
    RenameView {
        name: SqlQualifiedName,
        new: String,
        materialized: bool,
        if_exists: bool,
        conditional: bool,
    },
    SetViewSchema {
        name: SqlQualifiedName,
        schema: String,
        materialized: bool,
        if_exists: bool,
        conditional: bool,
    },
    DropView {
        name: SqlQualifiedName,
        materialized: bool,
        if_exists: bool,
        cascade: bool,
        conditional: bool,
        handler_free: bool,
    },
    CreateDomain {
        conditional: bool,
        name: SqlQualifiedName,
        base: Option<SqlQualifiedName>,
        base_type: String,
    },
    DropDomain {
        name: SqlQualifiedName,
        cascade: bool,
        conditional: bool,
    },
    CreateUnmodeledType {
        name: SqlQualifiedName,
    },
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
    ConditionalEnumCreation {
        name: SqlQualifiedName,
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
    Relation {
        table: SqlQualifiedName,
        if_exists: bool,
        only: bool,
        change: Box<SqlSchemaRelationObject>,
    },
    Comment {
        object_type: CommentObject,
        name: SqlQualifiedName,
        argument_types: Option<Vec<String>>,
        comment: Option<String>,
        conditional: bool,
    },
}

impl SqlSchemaAuxiliaryEvent {
    pub(crate) fn changes_only_enum_labels(&self) -> bool {
        matches!(
            self,
            Self::AddEnumValue { .. }
                | Self::RenameEnumValue { .. }
                | Self::ConditionalEnumMutation {
                    may_drop: false,
                    ..
                }
        )
    }

    pub(crate) fn affected_categories(&self) -> Vec<Cat> {
        match self {
            Self::Relation { change, .. } => vec![change.coverage_category()],
            Self::CreateView(_)
            | Self::DropView { .. }
            | Self::RenameView { .. }
            | Self::SetViewSchema { .. } => {
                vec![Cat::Columns, Cat::Indexes]
            }
            Self::DropDomain { cascade: true, .. } => Cat::ALL.to_vec(),
            Self::ConditionalRoutineMutation {
                replace: false,
                cascade: false,
                ..
            }
            | Self::ConditionalEnumMutation { cascade: false, .. }
            | Self::CreateDomain { .. }
            | Self::DropDomain { .. }
            | Self::CreateUnmodeledType { .. }
            | Self::CreateEnum { .. }
            | Self::ConditionalEnumCreation { .. }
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
            Self::Comment {
                object_type: CommentObject::View | CommentObject::MaterializedView,
                ..
            } => vec![Cat::TableComments],
            Self::Comment {
                object_type: CommentObject::Index,
                ..
            } => vec![Cat::Indexes],
            Self::Comment { .. } => Vec::new(),
        }
    }

    pub(crate) fn relation(&self) -> Option<&SqlQualifiedName> {
        match self {
            Self::Relation { table, .. } => Some(table),
            _ => None,
        }
    }
}
