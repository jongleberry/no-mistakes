pub(super) mod auxiliary;
mod constraints;
mod index;
pub use constraints::SqlSchemaConstraintDef;
mod mutation;
mod table_like;
use super::model::{SchemaCoverageCategory, SchemaIdentityKind};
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

impl SqlSchemaEvent {
    pub fn at(line: usize, source_order: Vec<usize>, kind: SqlSchemaEventKind) -> Self {
        Self {
            line,
            position_column: 1,
            execution_position: None,
            search_path: None,
            source_order,
            kind,
        }
    }

    pub fn position(&self) -> (usize, usize) {
        (self.line, self.position_column.max(1))
    }

    pub fn execution_position(&self) -> (usize, usize) {
        self.execution_position.unwrap_or_else(|| self.position())
    }

    pub fn precedes_write(&self, line: usize, column: usize) -> bool {
        self.execution_position() < (line, column)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlSchemaEventKind {
    Auxiliary(Box<auxiliary::SqlSchemaAuxiliaryEvent>),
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
        invalidate_incoming_foreign_keys: bool,
        rename_target: Option<String>,
    },
    CreateTable(SqlSchemaCreateTable),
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
        column: SqlSchemaColumnDef,
        constraints: Vec<SqlSchemaConstraintDef>,
    },
    AddConstraint {
        table: SqlQualifiedName,
        table_if_exists: bool,
        only: bool,
        constraint: SqlSchemaConstraintDef,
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
    OpaqueIndex {
        name: SqlQualifiedName,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpaqueTablePresence {
    None,
    All,
    TempTable(Option<String>),
    Schema(String),
    CreatedTable(SqlQualifiedName),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaCreateTable {
    pub table: SqlQualifiedName,
    pub temporary: bool,
    pub on_commit_drop: bool,
    pub if_not_exists: bool,
    pub partitioned: bool,
    pub partition_default: bool,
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
