use super::SqlQualifiedName;
use crate::schema_state::{SchemaCoverageCategory as Cat, SchemaPolicyCommand, SchemaTriggerMode};
use sqlparser::ast::{AlterTypeAddValue, AlterTypeRenameValue, CommentObject};

mod routine;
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
    pub conditional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaCreateTrigger {
    pub name: String,
    pub ast: Box<sqlparser::ast::CreateTrigger>,
    pub function: SqlQualifiedName,
    pub referenced_table: Option<SqlQualifiedName>,
    pub row_level: bool,
    pub replace: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaCreatePolicy {
    pub name: String,
    pub command: SchemaPolicyCommand,
    pub permissive: bool,
    pub roles: Vec<String>,
    pub using: Option<Box<sqlparser::ast::Expr>>,
    pub with_check: Option<Box<sqlparser::ast::Expr>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlSchemaRelationObject {
    CreateTrigger(SqlSchemaCreateTrigger),
    DropTrigger(String),
    TriggerMode {
        name: Option<String>,
        mode: SchemaTriggerMode,
    },
    CreatePolicy(SqlSchemaCreatePolicy),
    AlterPolicy(String, Box<sqlparser::ast::AlterPolicyOperation>),
    DropPolicy(String),
    RowSecurity {
        forced: bool,
        value: bool,
    },
    CommentTrigger(String, Option<String>),
    CommentPolicy(String, Option<String>),
}

impl SqlSchemaRelationObject {
    pub(crate) fn coverage_category(&self) -> Cat {
        match self {
            Self::CreateTrigger(..)
            | Self::DropTrigger(..)
            | Self::TriggerMode { .. }
            | Self::CommentTrigger(..) => Cat::Triggers,
            Self::CreatePolicy(..)
            | Self::AlterPolicy(..)
            | Self::DropPolicy(..)
            | Self::RowSecurity { .. }
            | Self::CommentPolicy(..) => Cat::Rls,
        }
    }

    pub(crate) fn referenced_relations_and_functions(
        &self,
    ) -> impl Iterator<Item = &SqlQualifiedName> {
        let trigger = match self {
            Self::CreateTrigger(trigger) => Some(trigger),
            _ => None,
        };
        trigger
            .into_iter()
            .flat_map(|trigger| std::iter::once(&trigger.function).chain(&trigger.referenced_table))
    }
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
    DropView {
        name: SqlQualifiedName,
        materialized: bool,
        if_exists: bool,
        cascade: bool,
        conditional: bool,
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
    },
}

impl SqlSchemaAuxiliaryEvent {
    pub(crate) fn affected_categories(&self) -> Vec<Cat> {
        match self {
            Self::Relation { change, .. } => vec![change.coverage_category()],
            Self::CreateView(_) | Self::DropView { .. } | Self::RenameView { .. } => {
                vec![Cat::Columns, Cat::Indexes]
            }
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
            Self::Comment {
                object_type: CommentObject::Index,
                ..
            } => vec![Cat::Indexes],
            Self::Comment { .. } => vec![Cat::Columns],
        }
    }

    pub(crate) fn relation(&self) -> Option<&SqlQualifiedName> {
        match self {
            Self::Relation { table, .. } => Some(table),
            _ => None,
        }
    }
}
