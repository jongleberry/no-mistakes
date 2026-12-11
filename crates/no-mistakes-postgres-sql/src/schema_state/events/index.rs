use super::CatalogGuardBinding;
use serde::{Deserialize, Serialize};

/// Decoded PostgreSQL object name retaining optional schema qualification.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SqlQualifiedName {
    pub schema: Option<String>,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaCreateIndex {
    pub name: Option<SqlQualifiedName>,
    pub table: SqlQualifiedName,
    pub unique: bool,
    pub access_method: String,
    pub keys: Vec<SqlSchemaIndexKeyDef>,
    pub include_columns: Vec<String>,
    pub predicate: Option<String>,
    pub ast: Box<sqlparser::ast::CreateIndex>,
    pub if_not_exists: bool,
    pub catalog_guard: Option<CatalogGuardBinding>,
    pub only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaIndexKeyDef {
    pub column: Option<String>,
    pub expression: String,
    pub inferred_name: Option<String>,
    pub opclass: Option<String>,
    pub collation: Option<String>,
    pub descending: bool,
    pub nulls_first: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaRenameIndex {
    pub name: SqlQualifiedName,
    pub new: String,
    pub if_exists: bool,
    pub conditional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaAttachIndex {
    pub parent: SqlQualifiedName,
    pub partition: SqlQualifiedName,
    pub if_exists: bool,
    pub conditional: bool,
}

impl super::SqlSchemaEventKind {
    #[doc(hidden)]
    pub fn is_copied_column_like_gap(&self) -> bool {
        matches!(self, Self::CreateTable(table) if !table.likes.is_empty())
    }
}
