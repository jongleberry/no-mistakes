use super::SqlQualifiedName;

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
