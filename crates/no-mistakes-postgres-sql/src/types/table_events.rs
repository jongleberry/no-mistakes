use super::SqlColumnMetadata;
use crate::idents::relation_suffix_key;
use std::borrow::Cow;

/// Search-path evidence available when replaying an unqualified CREATE.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SqlCreationNamespace {
    #[default]
    Ambient,
    Single(String),
    Ordered(Vec<String>),
    Unresolved,
}

impl SqlCreationNamespace {
    pub fn schema<'a>(&'a self, declared: Option<&'a str>) -> Option<&'a str> {
        match self {
            Self::Ambient => declared,
            Self::Single(schema) => Some(schema),
            Self::Ordered(_) | Self::Unresolved => None,
        }
    }

    /// Scope an unqualified mutation when a search-path change is known.
    pub fn mutation_key<'a>(
        scope: Option<&Self>,
        key: &'a str,
        declared: Option<&str>,
        mut exists: impl FnMut(&str) -> bool,
    ) -> Option<Cow<'a, str>> {
        let Some(scope) = scope.filter(|_| relation_suffix_key(key) == key) else {
            return Some(Cow::Borrowed(key));
        };
        let temporary = format!("pg_temp.{key}");
        let explicit_temp = matches!(scope, Self::Ordered(schemas) if schemas.iter().any(|schema| schema == "pg_temp"));
        if !explicit_temp && exists(&temporary) {
            return Some(Cow::Owned(temporary));
        }
        if let Self::Ordered(schemas) = scope {
            return schemas
                .iter()
                .map(|schema| format!("{schema}.{key}"))
                .find(|candidate| exists(candidate))
                .map(Cow::Owned);
        }
        if matches!(scope, Self::Ambient) && declared.is_none() {
            return Some(Cow::Borrowed(key));
        }
        scope
            .schema(declared)
            .map(|schema| Cow::Owned(format!("{schema}.{key}")))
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
            | Self::Drop {
                position_column, ..
            } => *position_column,
        };
        (self.line(), event_column)
    }

    /// Whether this statement is treated as running before a write.
    pub fn precedes_write(&self, line: usize, column: usize) -> bool {
        self.position() < (line, column)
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
