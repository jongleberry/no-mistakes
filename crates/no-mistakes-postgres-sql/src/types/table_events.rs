use super::SqlColumnMetadata;

/// Search-path evidence available when replaying an unqualified CREATE.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SqlCreationNamespace {
    #[default]
    Ambient,
    Single(String),
    Unresolved,
}

impl SqlCreationNamespace {
    pub fn schema<'a>(&'a self, declared: Option<&'a str>) -> Option<&'a str> {
        match self {
            Self::Ambient => declared,
            Self::Single(schema) => Some(schema),
            Self::Unresolved => None,
        }
    }
}

/// Ordered table catalog changes, retaining qualified and decoded last-component identities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlTableSchemaEvent {
    Create {
        temporary: bool,
        creation_namespace: SqlCreationNamespace,
        if_not_exists: bool,
        /// False for `AS SELECT`, `LIKE`, `CLONE`, `INHERITS`, and partitions, whose
        /// physical column order is not fully enumerated by `columns`.
        columns_complete: bool,
        source_order: Vec<usize>,
        /// 1-based physical line where the statement starts (0 when unknown).
        line: usize,
        position_column: usize,
        table: String,
        relation_key: String,
        unqualified_table: String,
        columns: Vec<SqlColumnMetadata>,
    },
    AddColumn {
        table_if_exists: bool,
        if_not_exists: bool,
        source_order: Vec<usize>,
        /// 1-based physical line where the statement starts (0 when unknown).
        line: usize,
        position_column: usize,
        table: String,
        relation_key: String,
        unqualified_table: String,
        column: SqlColumnMetadata,
    },
    DropColumn {
        cascade: bool,
        source_order: Vec<usize>,
        /// 1-based physical line where the statement starts (0 when unknown).
        line: usize,
        position_column: usize,
        table: String,
        relation_key: String,
        unqualified_table: String,
        columns: Vec<String>,
    },
    Drop {
        source_order: Vec<usize>,
        /// 1-based physical line where the statement starts (0 when unknown).
        line: usize,
        position_column: usize,
        table: String,
        relation_key: String,
        unqualified_table: String,
    },
}

impl SqlTableSchemaEvent {
    pub(crate) fn source_order(&self) -> &[usize] {
        match self {
            Self::Create { source_order, .. }
            | Self::AddColumn { source_order, .. }
            | Self::DropColumn { source_order, .. }
            | Self::Drop { source_order, .. } => source_order,
        }
    }

    pub(crate) fn line(&self) -> usize {
        match self {
            Self::Create { line, .. }
            | Self::AddColumn { line, .. }
            | Self::DropColumn { line, .. }
            | Self::Drop { line, .. } => *line,
        }
    }

    /// Whether this statement is treated as running before a write on `line`. Without
    /// columns, a same-line DROP is assumed to follow the write so the write stays checked.
    pub fn precedes_write(&self, line: usize, column: usize) -> bool {
        let event_column = match self {
            Self::Create {
                position_column, ..
            }
            | Self::AddColumn {
                position_column, ..
            }
            | Self::DropColumn {
                position_column, ..
            }
            | Self::Drop {
                position_column, ..
            } => *position_column,
        };
        self.line() < line || (self.line() == line && event_column < column)
    }

    pub(crate) fn line_mut(&mut self) -> &mut usize {
        match self {
            Self::Create { line, .. }
            | Self::AddColumn { line, .. }
            | Self::DropColumn { line, .. }
            | Self::Drop { line, .. } => line,
        }
    }

    pub(crate) fn source_order_mut(&mut self) -> &mut Vec<usize> {
        match self {
            Self::Create { source_order, .. }
            | Self::AddColumn { source_order, .. }
            | Self::DropColumn { source_order, .. }
            | Self::Drop { source_order, .. } => source_order,
        }
    }
}
