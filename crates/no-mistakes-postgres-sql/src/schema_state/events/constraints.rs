use super::SqlQualifiedName;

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
        nulls_not_distinct: bool,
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
        match_kind: sqlparser::ast::ConstraintReferenceMatchKind,
        on_delete: String,
        on_update: String,
        validated: bool,
        deferrable: bool,
        initially_deferred: bool,
        line: usize,
    },
    Check {
        name: Option<String>,
        column: Option<String>,
        expression: Box<sqlparser::ast::Expr>,
        no_inherit: bool,
        validated: bool,
        line: usize,
    },
}
