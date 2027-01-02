use super::super::model::{
    SchemaCoverageCategory, SchemaGeneratedKind, SchemaIdentityKind, SchemaRelationKind,
};
use super::{CatalogGuardBinding, SqlQualifiedName, SqlSchemaConstraintDef};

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
    pub(crate) collation: Option<String>,
    pub name: String,
    pub data_type: String,
    pub type_name: Option<SqlQualifiedName>,
    pub(crate) catalog_array: Option<String>,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaCreateTable {
    pub table: SqlQualifiedName,
    pub temporary: bool,
    pub opaque_query: bool,
    pub on_commit_drop: bool,
    pub if_not_exists: bool,
    pub catalog_guard: Option<CatalogGuardBinding>,
    pub kind: SchemaRelationKind,
    pub foreign_server: Option<String>,
    pub partition_default: bool,
    pub conditional: bool,
    pub partition_key: Option<Box<sqlparser::ast::Expr>>,
    pub partition_of: Option<SqlQualifiedName>,
    pub inherits: Vec<SqlQualifiedName>,
    pub likes: Vec<SqlSchemaTableLike>,
    /// CREATE TABLE OF gets its columns from a composite type. Source checks
    /// cannot treat the optional column overrides as a complete definition.
    pub of_type: bool,
    pub columns_complete: bool,
    pub opaque_categories: Vec<SchemaCoverageCategory>,
    pub opaque_column_reason: Option<String>,
    pub columns: Vec<SqlSchemaColumnDef>,
    pub constraints: Vec<SqlSchemaConstraintDef>,
}
