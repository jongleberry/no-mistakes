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

impl SqlSchemaConstraintDef {
    pub(crate) fn affected_categories(&self) -> Vec<super::SchemaCoverageCategory> {
        use super::SchemaCoverageCategory as Cat;
        match self {
            Self::PrimaryKey { .. } => vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
            Self::Unique { .. } => vec![Cat::Constraints, Cat::Indexes],
            Self::ForeignKey { .. } | Self::Check { .. } => vec![Cat::Constraints],
        }
    }

    pub(crate) fn name(&self) -> Option<&str> {
        match self {
            Self::PrimaryKey { name, .. }
            | Self::Unique { name, .. }
            | Self::ForeignKey { name, .. }
            | Self::Check { name, .. } => name.as_deref(),
        }
    }
}
