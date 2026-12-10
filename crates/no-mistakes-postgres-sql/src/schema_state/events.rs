pub(super) mod auxiliary;
mod constraints;
mod foreign;
pub use foreign::SqlSchemaForeignServerChange;
mod index;
pub use constraints::SqlSchemaConstraintDef;
mod mutation;
mod position;
mod table_like;
use super::model::{SchemaCoverageCategory, SchemaIdentityKind, SchemaRelationKind};
pub use index::SqlQualifiedName;
pub use index::{
    SqlSchemaAttachIndex, SqlSchemaCreateIndex, SqlSchemaIndexKeyDef, SqlSchemaRenameIndex,
};
pub use mutation::SqlSchemaTableMutation;
pub use table_like::{SqlSchemaColumnDef, SqlSchemaTableLike};
/// Ordered schema-state replay event extracted during the shared schema-facts pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaEvent {
    pub line: usize,
    pub position_column: usize,
    pub execution_position: Option<(usize, usize)>,
    pub search_path: Option<crate::types::SqlCreationNamespace>,
    pub source_order: Vec<usize>,
    pub kind: SqlSchemaEventKind,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlSchemaEventKind {
    Auxiliary(Box<auxiliary::SqlSchemaAuxiliaryEvent>),
    CreateSchema {
        name: String,
        conditional: bool,
    },
    BeginTransaction,
    DiscardSession,
    DiscardTemp {
        conditional: bool,
    },
    CommitTransaction {
        chain: bool,
    },
    RollbackTransaction {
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
        only: bool,
        categories: Vec<SchemaCoverageCategory>,
        reason: String,
        partition: Option<SqlQualifiedName>,
        attaches_partition: bool,
        invalidate_incoming_foreign_keys: bool,
        rename_target: Option<String>,
        preserves_namespace: bool,
    },
    CreateTable(SqlSchemaCreateTable),
    ForeignServer {
        change: SqlSchemaForeignServerChange,
        conditional: bool,
    },
    AlterTable {
        table: SqlQualifiedName,
        if_exists: bool,
        only: bool,
        mutation: SqlSchemaTableMutation,
    },
    AddColumn {
        table: SqlQualifiedName,
        table_if_exists: bool,
        only: bool,
        if_not_exists: bool,
        catalog_guard: bool,
        column: SqlSchemaColumnDef,
        constraints: Vec<SqlSchemaConstraintDef>,
    },
    AddConstraint {
        table: SqlQualifiedName,
        table_if_exists: bool,
        only: bool,
        constraint: SqlSchemaConstraintDef,
        guard: Option<ConstraintGuard>,
    },
    ValidateConstraint {
        table: SqlQualifiedName,
        only: bool,
        name: String,
    },
    SetColumnDefault {
        table: SqlQualifiedName,
        only: bool,
        column: String,
        default_expression: Option<Box<sqlparser::ast::Expr>>,
    },
    SetColumnNotNull {
        table: SqlQualifiedName,
        only: bool,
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
        foreign: bool,
        conditional: bool,
    },
    CreateIndex(SqlSchemaCreateIndex),
    RenameIndex(SqlSchemaRenameIndex),
    AttachIndex(SqlSchemaAttachIndex),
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
        table_presence: OpaqueTablePresence,
    },
    ConditionalDropIndex(SqlQualifiedName),
    OpaqueIndex {
        name: SqlQualifiedName,
        reason: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogGuardBinding {
    Qualified,
    SearchPath,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstraintGuard {
    pub relation: Option<SqlQualifiedName>,
    pub catalog_qualified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpaqueTablePresence {
    None,
    All,
    TempTable(Option<String>),
    Schema(String),
    DroppedTable,
    CreatedTable {
        table: SqlQualifiedName,
        if_not_exists: bool,
        inherits: Vec<SqlQualifiedName>,
        partition_of: Option<SqlQualifiedName>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaCreateTable {
    pub table: SqlQualifiedName,
    pub temporary: bool,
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
    pub columns_complete: bool,
    pub opaque_categories: Vec<SchemaCoverageCategory>,
    pub opaque_column_reason: Option<String>,
    pub columns: Vec<SqlSchemaColumnDef>,
    pub constraints: Vec<SqlSchemaConstraintDef>,
}
