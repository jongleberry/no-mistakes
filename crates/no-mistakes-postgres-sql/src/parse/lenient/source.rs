use crate::erased_visit::VisitErased;
use sqlparser::ast::{DiscardObject, ObjectName, Query, SetExpr, Statement, Visitor};
use sqlparser::tokenizer::{Location, TokenWithSpan};
use std::ops::ControlFlow;
use std::sync::Arc;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum UtilityRecovery {
    Standalone,
    DoBody,
}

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
    pub(crate) decoded_literal: bool,
    pub(crate) policy_start: Option<Location>,
    pub(crate) partition_complete: bool,
    pub(crate) utility_recovery: Option<UtilityRecovery>,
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
        statements
            .iter()
            .any(|item| item.utility_recovery.is_some())
            && statements.iter().all(Self::recovered)
    }

    #[doc(hidden)]
    pub fn is_complete_standalone_utility_recovery(statements: &[Self]) -> bool {
        Self::is_complete_utility_recovery(statements)
            && statements.iter().all(|item| {
                !item.function_projection
                    || item.utility_recovery == Some(UtilityRecovery::Standalone)
            })
    }

    #[doc(hidden)]
    pub fn policy_start(&self) -> Location {
        self.policy_start.unwrap_or_else(Location::empty)
    }

    #[doc(hidden)]
    pub fn complete_for_inventory(&self) -> bool {
        self.utility_recovery.is_none() && (self.complete || self.partition_complete)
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
            decoded_literal: false,
            policy_start: None,
            partition_complete: false,
            utility_recovery: None,
            chunk_tokens: None,
            recovery_failure: None,
        }
    }

    pub(super) fn utility(kind: UtilityRecovery) -> Self {
        Self {
            complete: true,
            utility_recovery: Some(kind),
            ..Self::functions(
                Statement::Discard {
                    object_type: DiscardObject::ALL,
                },
                false,
            )
        }
    }

    pub(super) fn certify_do_body(statements: &mut [Self]) -> Self {
        for statement in statements {
            statement.utility_recovery = Some(UtilityRecovery::DoBody);
        }
        Self::utility(UtilityRecovery::DoBody)
    }

    pub(super) fn recovered_expression(&self) -> bool {
        self.function_projection
            && self.recovery_failure.is_none()
            && !has_relation(&self.statement)
    }

    fn recovered(&self) -> bool {
        if self.decoded_literal {
            return false;
        }
        if self.function_projection {
            return self.utility_recovery.is_some() && self.recovered_expression();
        }
        let start = super::recover::locations::chunk_start(self.chunk_tokens.as_deref());
        self.complete
            && self.recovery_failure.is_none()
            && start.is_some()
            && self.policy_start == start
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

pub(super) fn has_relation(value: &impl VisitErased) -> bool {
    value.visit_erased(&mut RelationRead).is_break()
}

pub(super) struct RelationRead;

impl Visitor for RelationRead {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        table_arm(&query.body)
    }

    fn pre_visit_relation(&mut self, _: &ObjectName) -> ControlFlow<()> {
        ControlFlow::Break(())
    }
}

fn table_arm(body: &SetExpr) -> ControlFlow<()> {
    match body {
        SetExpr::Table(_) => ControlFlow::Break(()),
        SetExpr::SetOperation { left, right, .. } => {
            table_arm(left)?;
            table_arm(right)
        }
        _ => ControlFlow::Continue(()),
    }
}
