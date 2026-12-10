use super::super::model::{SchemaGeneratedKind, SchemaIdentityKind};
use super::SqlQualifiedName;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaTableLike {
    pub source: SqlQualifiedName,
    pub before_column: usize,
    pub line: usize,
    pub comments: bool,
    pub constraints: bool,
    pub defaults: bool,
    pub generated: bool,
    pub identity: bool,
    pub indexes: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaColumnDef {
    pub name: String,
    pub data_type: String,
    pub type_name: Option<SqlQualifiedName>,
    pub nullable: bool,
    pub not_null_no_inherit: bool,
    pub not_null_name: Option<String>,
    pub default_expression: Option<Box<sqlparser::ast::Expr>>,
    pub generated: Option<SchemaGeneratedKind>,
    pub generated_expression: Option<Box<sqlparser::ast::Expr>>,
    pub identity: Option<SchemaIdentityKind>,
    pub is_serial: bool,
    pub line: usize,
}
