use super::SqlFunctionClause;
use crate::statement_facts::{SqlIsolation, SqlIsolationChanges};

/// One function expression, excluding column and alias identifiers.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SqlFunctionCallFact {
    pub name_parts: Vec<String>,
    pub line: usize,
    pub column: usize,
    /// None for calls outside the supported clauses, including FROM and GROUP BY.
    pub clause: Option<SqlFunctionClause>,
    #[doc(hidden)]
    pub in_cte: bool,
    pub(crate) in_stored_routine: bool,
}

impl SqlFunctionCallFact {
    /// Construct a call fact outside a CTE.
    pub fn new(
        name_parts: Vec<String>,
        line: usize,
        column: usize,
        clause: Option<SqlFunctionClause>,
    ) -> Self {
        Self {
            name_parts,
            line,
            column,
            clause,
            in_cte: false,
            in_stored_routine: false,
        }
    }

    #[doc(hidden)]
    pub fn is_builtin_advisory_acquisition(&self) -> bool {
        self.name_parts.split_last().is_some_and(|(name, schema)| {
            (schema.is_empty() || schema == ["pg_catalog"])
                && matches!(
                    name.as_str(),
                    "pg_advisory_lock"
                        | "pg_advisory_lock_shared"
                        | "pg_advisory_xact_lock"
                        | "pg_advisory_xact_lock_shared"
                        | "pg_try_advisory_lock"
                        | "pg_try_advisory_lock_shared"
                        | "pg_try_advisory_xact_lock"
                        | "pg_try_advisory_xact_lock_shared"
                )
        })
    }

    pub fn isolation_at(
        &self,
        isolation: &SqlIsolationChanges,
        line: usize,
        column: usize,
        inherited: Option<SqlIsolation>,
    ) -> SqlIsolation {
        if self.in_stored_routine {
            SqlIsolation::Unknown
        } else {
            isolation.at(line, column, inherited)
        }
    }
}
