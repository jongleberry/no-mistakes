use super::SqlQualifiedName;
use crate::schema_state::{SchemaPolicyCommand, SchemaTriggerMode};
use sqlparser::ast::{AlterTypeAddValue, CommentObject};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaCreateView {
    pub name: SqlQualifiedName,
    pub query: Box<sqlparser::ast::Query>,
    pub relations: Vec<SqlQualifiedName>,
    pub functions: Vec<SqlQualifiedName>,
    pub dependencies_complete: bool,
    pub materialized: bool,
    pub temporary: bool,
    pub replace: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaFunctionRef {
    pub name: SqlQualifiedName,
    pub argument_types: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaCreateFunction {
    pub target: SqlSchemaFunctionRef,
    pub arguments: Vec<crate::schema_state::SchemaFunctionArgument>,
    pub argument_and_result_types: Vec<String>,
    pub definition: String,
    pub body: Option<String>,
    pub language: Option<String>,
    pub returns_set: bool,
    pub replace: bool,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlSchemaAuxiliaryEvent {
    CreateView(SqlSchemaCreateView),
    DropView {
        name: SqlQualifiedName,
        materialized: bool,
        if_exists: bool,
        cascade: bool,
    },
    CreateEnum {
        name: SqlQualifiedName,
        values: Vec<String>,
    },
    AddEnumValue {
        name: SqlQualifiedName,
        change: AlterTypeAddValue,
    },
    DropType {
        name: SqlQualifiedName,
        if_exists: bool,
        cascade: bool,
    },
    CreateFunction(SqlSchemaCreateFunction),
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
