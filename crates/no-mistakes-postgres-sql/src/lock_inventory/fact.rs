use crate::statement_facts::{SqlIsolation, SqlIsolationChanges};
use sqlparser::tokenizer::{Location, Span};

#[derive(Debug, Clone, PartialEq, Eq)]
#[doc(hidden)]
pub struct InventoryLockFact {
    pub category: String,
    pub fingerprint: String,
    pub line: usize,
    pub column: usize,
    pub statement_start_line: usize,
    pub statement_start_column: usize,
    pub statement_end_line: usize,
    pub(crate) in_stored_routine: bool,
    pub(crate) routine_origins: std::sync::Arc<[(usize, usize)]>,
    pub routine_statement: Option<(std::sync::Arc<str>, usize, usize, usize)>,
}

impl InventoryLockFact {
    pub(super) fn new(category: &str, statement: &str, at: Location, span: Span) -> Self {
        Self {
            category: category.to_owned(),
            fingerprint: format!("{category}:{statement}"),
            line: at.line as usize,
            column: at.column as usize,
            statement_start_line: span.start.line as usize,
            statement_start_column: span.start.column as usize,
            statement_end_line: span.end.line as usize,
            in_stored_routine: false,
            routine_statement: None,
            routine_origins: Default::default(),
        }
    }

    pub fn marker_line(&self, line: usize, column: usize) -> usize {
        self.routine_statement.as_ref().map_or(line, |(sql, ..)| {
            Self::source_line(sql, &self.routine_origins, line, column)
        })
    }

    pub(crate) fn source_line(
        sql: &str,
        origins: &[(usize, usize)],
        line: usize,
        column: usize,
    ) -> usize {
        let mut offset = 0;
        for text in sql.split_inclusive('\n').take(line.saturating_sub(1)) {
            offset += text.chars().count();
        }
        offset += column.saturating_sub(1);
        let index = origins.partition_point(|origin| origin.0 <= offset);
        origins[index - 1].1
    }

    pub fn isolation_at(
        &self,
        isolation: &SqlIsolationChanges,
        inherited: Option<SqlIsolation>,
    ) -> SqlIsolation {
        if self.in_stored_routine {
            SqlIsolation::Unknown
        } else {
            isolation.at(self.line, self.column, inherited)
        }
    }
}
