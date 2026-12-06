use super::SqlQualifiedName;
use crate::schema_state::{SchemaCoverageCategory as Cat, SchemaPolicyCommand, SchemaTriggerMode};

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
