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
    pub ast: Box<sqlparser::ast::CreateIndex>,
    pub if_not_exists: bool,
    pub only: bool,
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
