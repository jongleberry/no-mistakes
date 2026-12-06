mod index;
use super::model::{SchemaCoverageCategory, SchemaGeneratedKind, SchemaIdentityKind};
pub use index::{SqlSchemaCreateIndex, SqlSchemaIndexKeyDef};
use serde::{Deserialize, Serialize};

/// Decoded PostgreSQL object name retaining optional schema qualification.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SqlQualifiedName {
    pub schema: Option<String>,
    pub name: String,
}

/// Ordered schema-state replay event extracted during the shared schema-facts pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaEvent {
    pub line: usize,
    pub source_order: Vec<usize>,
    pub kind: SqlSchemaEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlSchemaEventKind {
    BeginTransaction,
    DiscardSession,
    CommitTransaction {
        chain: bool,
    },
    SearchPath {
        schemas: Vec<String>,
        default: bool,
        local: bool,
    },
    UnknownSearchPath {
        local: Option<bool>,
    },
    OpaqueAlter {
        table: SqlQualifiedName,
        if_exists: bool,
        categories: Vec<SchemaCoverageCategory>,
        reason: String,
        partition: Option<SqlQualifiedName>,
        invalidate_incoming_foreign_keys: bool,
    },
    CreateTable(SqlSchemaCreateTable),
    AddColumn {
        table: SqlQualifiedName,
        table_if_exists: bool,
        if_not_exists: bool,
        column: SqlSchemaColumnDef,
        constraints: Vec<SqlSchemaConstraintDef>,
    },
    AddConstraint {
        table: SqlQualifiedName,
        table_if_exists: bool,
        constraint: SqlSchemaConstraintDef,
    },
    ValidateConstraint {
        table: SqlQualifiedName,
        name: String,
    },
    SetColumnDefault {
        table: SqlQualifiedName,
        column: String,
        default_expression: Option<String>,
    },
    SetColumnNotNull {
        table: SqlQualifiedName,
        column: String,
        not_null: bool,
    },
    AddColumnIdentity {
        table: SqlQualifiedName,
        column: String,
        identity: SchemaIdentityKind,
    },
    DropTable {
        table: SqlQualifiedName,
        if_exists: bool,
        cascade: bool,
    },
    CreateView {
        name: SqlQualifiedName,
        temporary: bool,
        if_not_exists: bool,
    },
    DropView {
        name: SqlQualifiedName,
    },
    AlterView {
        name: SqlQualifiedName,
        new_name: SqlQualifiedName,
        rename_only: bool,
    },
    CreateIndex(SqlSchemaCreateIndex),
    DropIndex {
        name: SqlQualifiedName,
        if_exists: bool,
        cascade: bool,
    },
    CreateSequence {
        name: SqlQualifiedName,
        if_not_exists: bool,
        temporary: bool,
        owned_by: Option<Option<Vec<String>>>,
    },
    AlterSequenceOwner {
        name: SqlQualifiedName,
        if_exists: bool,
        owner: Option<Vec<String>>,
    },
    DropSequence {
        name: SqlQualifiedName,
        if_exists: bool,
        cascade: bool,
    },
    CommentTable {
        table: SqlQualifiedName,
        comment: Option<String>,
    },
    CommentColumn {
        table: SqlQualifiedName,
        column: String,
        comment: Option<String>,
    },
    Opaque {
        target: Option<SqlQualifiedName>,
        categories: Vec<SchemaCoverageCategory>,
        reason: String,
    },
    OpaqueIndex {
        name: SqlQualifiedName,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaCreateTable {
    pub table: SqlQualifiedName,
    pub temporary: bool,
    pub on_commit_drop: bool,
    pub if_not_exists: bool,
    pub partitioned: bool,
    pub partition_key: Option<String>,
    pub partition_of: Option<SqlQualifiedName>,
    pub inherits: Vec<SqlQualifiedName>,
    pub columns_complete: bool,
    pub opaque_categories: Vec<SchemaCoverageCategory>,
    pub opaque_column_reason: Option<String>,
    pub columns: Vec<SqlSchemaColumnDef>,
    pub constraints: Vec<SqlSchemaConstraintDef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaColumnDef {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
    pub default_expression: Option<String>,
    pub generated: Option<SchemaGeneratedKind>,
    pub generated_expression: Option<String>,
    pub identity: Option<SchemaIdentityKind>,
    pub is_serial: bool,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlSchemaConstraintDef {
    PrimaryKey {
        name: Option<String>,
        columns: Vec<String>,
        deferrable: bool,
        include_columns: Vec<String>,
        line: usize,
    },
    Unique {
        name: Option<String>,
        columns: Vec<String>,
        deferrable: bool,
        include_columns: Vec<String>,
        line: usize,
    },
    ForeignKey {
        name: Option<String>,
        columns: Vec<String>,
        referenced_table: SqlQualifiedName,
        referenced_columns: Vec<String>,
        on_delete: String,
        on_update: String,
        validated: bool,
        deferrable: bool,
        line: usize,
    },
    Check {
        name: Option<String>,
        column: Option<String>,
        definition: String,
        validated: bool,
        line: usize,
    },
}
