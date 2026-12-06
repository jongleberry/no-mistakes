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
    pub definition: String,
    pub if_not_exists: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaIndexKeyDef {
    pub column: Option<String>,
    pub expression: String,
    pub inferred_name: Option<String>,
    pub opclass: Option<String>,
    pub descending: bool,
    pub nulls_first: bool,
}

impl super::SqlSchemaEventKind {
    #[doc(hidden)]
    pub fn is_copied_column_like_gap(&self) -> bool {
        matches!(
            self,
            Self::CreateTable(table)
                if table
                    .opaque_column_reason
                    .as_deref()
                    .is_some_and(|reason| reason.starts_with("CREATE TABLE LIKE "))
        )
    }
}
