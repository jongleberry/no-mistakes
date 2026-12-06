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
