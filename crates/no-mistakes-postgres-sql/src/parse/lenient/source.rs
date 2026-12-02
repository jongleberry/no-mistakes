use sqlparser::ast::{DiscardObject, Statement};
use sqlparser::tokenizer::{Location, TokenWithSpan};
use std::sync::Arc;

/// Recovered SQL borrows the tokenized fragment that produced its AST spans.
#[derive(Debug)]
pub struct LocatedStatement {
    pub statement: Statement,
    pub source: Option<Arc<[TokenWithSpan]>>,
    /// Recovered procedural expressions supply calls without changing legacy
    /// statement, query, or lifecycle projections.
    pub(crate) function_projection: bool,
    /// Only the recovery wrapper projection is synthetic; nested SQL stays scoped.
    pub(crate) synthetic_select: bool,
    pub(crate) recovered_functions: Vec<crate::SqlFunctionCallFact>,
    pub(crate) policy_arbiter: Option<crate::source::PolicyArbiter>,
    /// The statement is the entire semicolon-delimited chunk, not a recovery from a failed chunk.
    pub complete: bool,
    pub(crate) policy_start: Option<Location>,
    pub(crate) partition_complete: bool,
    pub(crate) utility_recovery: bool,
    /// Tokens of the semicolon chunk this statement was recovered from.
    /// Shared by every statement that came from that chunk, including a marker
    /// left behind when the chunk produced no statement.
    pub chunk_tokens: Option<Arc<[TokenWithSpan]>>,
    /// Original failed chunk, retained when an enclosing DO body replaces chunk tokens.
    pub recovery_failure: Option<super::super::super::types::SqlUnanalyzableStatement>,
}

impl LocatedStatement {
    #[doc(hidden)]
    pub fn is_complete_utility_recovery(statements: &[Self]) -> bool {
        statements.iter().any(|item| item.utility_recovery)
            && statements.iter().all(Self::recovered)
    }

    #[doc(hidden)]
    pub fn policy_start(&self) -> Location {
        self.policy_start.unwrap_or_else(Location::empty)
    }

    #[doc(hidden)]
    pub fn complete_for_inventory(&self) -> bool {
        self.complete || self.partition_complete
    }

    pub(super) fn plain(statement: Statement) -> Self {
        Self {
            statement,
            source: None,
            function_projection: false,
            synthetic_select: false,
            recovered_functions: Vec::new(),
            policy_arbiter: None,
            complete: false,
            policy_start: None,
            partition_complete: false,
            utility_recovery: false,
            chunk_tokens: None,
            recovery_failure: None,
        }
    }

    pub(super) fn utility() -> Self {
        Self {
            complete: true,
            utility_recovery: true,
            ..Self::functions(
                Statement::Discard {
                    object_type: DiscardObject::ALL,
                },
                false,
            )
        }
    }

    pub(super) fn recovered_expression(&self) -> bool {
        self.function_projection && self.recovery_failure.is_none()
    }

    fn recovered(&self) -> bool {
        self.recovery_failure.is_none() && (self.complete || self.function_projection)
    }

    pub(super) fn failed_source(sql: &str, line: usize, column: usize, ordinal: usize) -> Self {
        Self {
            recovery_failure: Some(super::recover::failed_source(sql, line, column, ordinal)),
            ..Self::functions(
                Statement::Discard {
                    object_type: DiscardObject::ALL,
                },
                false,
            )
        }
    }
    pub(super) fn functions(statement: Statement, synthetic_select: bool) -> Self {
        Self {
            function_projection: true,
            synthetic_select,
            ..Self::plain(statement)
        }
    }
}
