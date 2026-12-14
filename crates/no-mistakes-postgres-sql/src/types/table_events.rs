use super::SqlColumnMetadata;
mod namespace;
pub use namespace::SqlCreationNamespace;

/// Ordered table catalog changes, retaining qualified and decoded last-component identities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SqlTableSchemaEvent {
    Create {
        temporary: bool,
        #[doc(hidden)]
        explicit_temporary: bool,
        on_commit_drop: bool,
        creation_namespace: SqlCreationNamespace,
        if_not_exists: bool,
        /// False for `AS SELECT`, `LIKE`, `CLONE`, `INHERITS`, and partitions, whose
        /// physical column order is not fully enumerated by `columns`.
        columns_complete: bool,
        source_order: Vec<usize>,
        /// 1-based physical line where the statement starts (0 when unknown).
        line: usize,
        position_column: usize,
        #[doc(hidden)]
        execution_position: Option<(usize, usize)>,
        table: String,
        relation_key: String,
        unqualified_table: String,
        columns: Vec<SqlColumnMetadata>,
    },
    AddColumn {
        table_if_exists: bool,
        if_not_exists: bool,
        source_order: Vec<usize>,
        line: usize,
        position_column: usize,
        #[doc(hidden)]
        execution_position: Option<(usize, usize)>,
        search_path: Option<SqlCreationNamespace>,
        table: String,
        relation_key: String,
        unqualified_table: String,
        column: SqlColumnMetadata,
    },
    DropColumn {
        if_exists: bool,
        cascade: bool,
        source_order: Vec<usize>,
        line: usize,
        position_column: usize,
        #[doc(hidden)]
        execution_position: Option<(usize, usize)>,
        search_path: Option<SqlCreationNamespace>,
        table: String,
        relation_key: String,
        unqualified_table: String,
        columns: Vec<String>,
    },
    SetSchema {
        if_exists: bool,
        schema: String,
        source_order: Vec<usize>,
        line: usize,
        position_column: usize,
        execution_position: Option<(usize, usize)>,
        search_path: Option<SqlCreationNamespace>,
        relation_key: String,
    },
    Drop {
        if_exists: bool,
        #[doc(hidden)]
        on_commit_only: bool,
        source_order: Vec<usize>,
        line: usize,
        position_column: usize,
        #[doc(hidden)]
        execution_position: Option<(usize, usize)>,
        search_path: Option<SqlCreationNamespace>,
        table: String,
        relation_key: String,
        unqualified_table: String,
    },
}

mod positions;

impl SqlTableSchemaEvent {
    pub(crate) fn line(&self) -> usize {
        match self {
            Self::Create { line, .. }
            | Self::AddColumn { line, .. }
            | Self::DropColumn { line, .. }
            | Self::SetSchema { line, .. }
            | Self::Drop { line, .. } => *line,
        }
    }

    pub fn position(&self) -> (usize, usize) {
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
            | Self::SetSchema {
                position_column, ..
            }
            | Self::Drop {
                position_column, ..
            } => *position_column,
        };
        (self.line(), event_column)
    }

    pub fn execution_position(&self) -> (usize, usize) {
        let execution_position = match self {
            Self::Create {
                execution_position, ..
            }
            | Self::AddColumn {
                execution_position, ..
            }
            | Self::DropColumn {
                execution_position, ..
            }
            | Self::SetSchema {
                execution_position, ..
            }
            | Self::Drop {
                execution_position, ..
            } => *execution_position,
        };
        execution_position.unwrap_or_else(|| self.position())
    }

    pub(crate) fn set_execution_position(&mut self, pos: (usize, usize)) {
        let slot = match self {
            Self::Create {
                execution_position, ..
            }
            | Self::AddColumn {
                execution_position, ..
            }
            | Self::DropColumn {
                execution_position, ..
            }
            | Self::SetSchema {
                execution_position, ..
            }
            | Self::Drop {
                execution_position, ..
            } => execution_position,
        };
        *slot = Some(pos);
    }

    /// Whether this statement is treated as running before a write.
    pub fn precedes_write(&self, line: usize, column: usize) -> bool {
        self.execution_position() < (line, column)
    }
    pub(crate) fn line_mut(&mut self) -> &mut usize {
        match self {
            Self::Create { line, .. }
            | Self::AddColumn { line, .. }
            | Self::DropColumn { line, .. }
            | Self::SetSchema { line, .. }
            | Self::Drop { line, .. } => line,
        }
    }

    pub(crate) fn position_column_mut(&mut self) -> &mut usize {
        match self {
            Self::Create {
                position_column, ..
            }
            | Self::AddColumn {
                position_column, ..
            }
            | Self::DropColumn {
                position_column, ..
            }
            | Self::SetSchema {
                position_column, ..
            }
            | Self::Drop {
                position_column, ..
            } => position_column,
        }
    }

    pub(crate) fn source_order_mut(&mut self) -> &mut Vec<usize> {
        match self {
            Self::Create { source_order, .. }
            | Self::AddColumn { source_order, .. }
            | Self::DropColumn { source_order, .. }
            | Self::SetSchema { source_order, .. }
            | Self::Drop { source_order, .. } => source_order,
        }
    }
}
