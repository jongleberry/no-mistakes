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

impl super::SqlSchemaEvent {
    /// The one table or view that an `ALTER` names, when it touches no other.
    pub fn altered_relation(&self) -> Option<&str> {
        use super::SqlSchemaEventKind as Kind;
        match &self.kind {
            Kind::AddColumn { table, .. }
            | Kind::AddConstraint { table, .. }
            | Kind::ValidateConstraint { table, .. }
            | Kind::OpaqueAlter {
                table,
                partition: None,
                ..
            } => Some(&table.name),
            Kind::AlterTable {
                table, mutation, ..
            } if mutation.other_relation().is_none() => Some(&table.name),
            _ => None,
        }
    }

    /// The constraints that this statement declares.
    pub fn constraints(&self) -> &[SqlSchemaConstraintDef] {
        use super::SqlSchemaEventKind as Kind;
        match &self.kind {
            Kind::CreateTable(table) => table.constraints.as_slice(),
            Kind::AddColumn { constraints, .. } => constraints.as_slice(),
            Kind::AddConstraint { constraint, .. } => std::slice::from_ref(constraint),
            _ => &[],
        }
    }

    /// The line of each of these constraints; schema replay records it.
    pub fn constraint_lines(&self) -> impl Iterator<Item = usize> + '_ {
        self.constraints()
            .iter()
            .map(|constraint| match constraint {
                SqlSchemaConstraintDef::PrimaryKey { line, .. }
                | SqlSchemaConstraintDef::Unique { line, .. }
                | SqlSchemaConstraintDef::ForeignKey { line, .. }
                | SqlSchemaConstraintDef::Check { line, .. } => *line,
            })
    }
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

    pub fn name(&self) -> Option<&str> {
        match self {
            Self::PrimaryKey { name, .. }
            | Self::Unique { name, .. }
            | Self::ForeignKey { name, .. }
            | Self::Check { name, .. } => name.as_deref(),
        }
    }
}
