pub(super) mod auxiliary;
mod constraints;
mod guards;
pub use guards::{CatalogGuardBinding, ConstraintGuard};
mod foreign;
pub use foreign::SqlSchemaForeignServerChange;
mod index;
pub use constraints::SqlSchemaConstraintDef;
mod mutation;
mod position;
mod table_like;
use super::model::{SchemaCoverageCategory, SchemaIdentityKind};
pub use index::SqlQualifiedName;
pub use index::{
    SqlSchemaAttachIndex, SqlSchemaCreateIndex, SqlSchemaIndexKeyDef, SqlSchemaRenameIndex,
};
pub use mutation::SqlSchemaTableMutation;
pub use table_like::{SqlSchemaColumnDef, SqlSchemaCreateTable, SqlSchemaTableLike};
/// Ordered schema-state replay event extracted during the shared schema-facts pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaEvent {
    pub line: usize,
    pub position_column: usize,
    pub execution_position: Option<(usize, usize)>,
    pub search_path: Option<crate::types::SqlCreationNamespace>,
    pub source_order: Vec<usize>,
    /// The same `DO` block runs an `EXECUTE` whose text nobody can read.
    pub beside_unread: bool,
    pub kind: SqlSchemaEventKind,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlSchemaEventKind {
    Auxiliary(Box<auxiliary::SqlSchemaAuxiliaryEvent>),
    CreateSchema {
        name: String,
        conditional: bool,
    },
    /// A statement can introduce types that schema replay does not enumerate.
    OpaqueTypeInventory,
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
        displaced_columns: Vec<String>,
        introduced_column: Option<String>,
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
        addition: usize,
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
        conditional: bool,
        table: SqlQualifiedName,
        column: String,
        comment: Option<String>,
    },
    Opaque {
        target: Option<SqlQualifiedName>,
        categories: Vec<SchemaCoverageCategory>,
        reason: String,
        table_presence: OpaqueTablePresence,
        opaque_query: bool,
    },
    ConditionalDropIndex {
        name: SqlQualifiedName,
        cascade: bool,
    },
    OpaqueIndex {
        name: SqlQualifiedName,
        reason: String,
    },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpaqueTablePresence {
    None,
    All,
    TempTable(Option<String>, bool),
    RenameSchema(String, String),
    /// Only tables in these schemas, and their descendants, can have other generated columns.
    DroppedSchemas(Vec<String>),
    DroppedTable,
    CreatedSequence,
    CreatedTable {
        table: SqlQualifiedName,
        if_not_exists: bool,
        inherits: Vec<SqlQualifiedName>,
        partition_of: Option<SqlQualifiedName>,
    },
}
