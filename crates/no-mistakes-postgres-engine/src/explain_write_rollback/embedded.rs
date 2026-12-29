//! Embedded JavaScript/TypeScript EXPLAIN ANALYZE rollback analysis.
//!
//! Runs on the already-parsed OXC `Program` during embedded SQL fact
//! collection (no second parse) and computes, for each executor call, whether
//! it runs inside an active transaction on the same executor that rolls back
//! on every path (including throws) or inside an enclosing helper callback.

mod call;
mod expr;
mod flow;
mod flow_blocks;
mod flow_control;
mod flow_decls;
mod handle_apply;
mod handle_flow;
pub(crate) mod handle_syntax;
mod handle_uses;
mod handles;
mod helpers;
mod program;
pub mod sql;
mod state;

use crate::embedded::EmbeddedSqlCall;
use crate::embedded::EmbeddedSqlFileFacts;
use crate::fx::FxHashMap;
use oxc_ast::ast::Program;

pub use handle_flow::FactoryHandleRollback;
pub use sql::{analyze_sql, unread_may_explain, EmbeddedSqlExplainOutcome};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollbackStatus {
    /// Rolled back on every path (normal, return, throw) with no commit after.
    RolledBack,
    /// Not rolled back on every path, and no commit observed after.
    Pending,
    /// Committed on at least one reachable path after the write.
    Committed,
}

impl RollbackStatus {
    pub(crate) fn join(self, other: Self) -> Self {
        match (self, other) {
            (Self::Committed, _) | (_, Self::Committed) => Self::Committed,
            (Self::Pending, _) | (_, Self::Pending) => Self::Pending,
            (Self::RolledBack, Self::RolledBack) => Self::RolledBack,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnclosingRollbackHelper {
    /// Span of the enclosing helper call expression, resolved by the rule through the graph.
    pub call_span: (u32, u32),
    /// Zero-based argument index of the inline callback in the helper call.
    pub callback_argument: usize,
    /// Whether the executor matches the callback's parameter (or callback has no parameters).
    pub executor_matches_callback: bool,
    /// Post-call status inside the callback body (`Committed` if COMMIT ran after).
    pub callback_status: RollbackStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedExplainRollback {
    pub call_span: (u32, u32),
    /// True when the same executor definitely started a transaction before this call.
    pub in_transaction: bool,
    /// Status of a write at this call across all subsequent paths in the enclosing function.
    pub post_status: RollbackStatus,
    /// Enclosing calls, not yet matched to a configured helper, that take this call's inline callback.
    pub enclosing_helpers: Vec<EnclosingRollbackHelper>,
    /// Leading SQL prefix when `call.sql_text` is `None` (e.g. `"EXPLAIN " + dynSql`).
    pub dynamic_prefix: Option<String>,
    /// Status under the assumption that the executor is a transaction factory's
    /// handle. The rule uses it only when the factory is configured.
    pub factory_handle: Option<FactoryHandleRollback>,
}

/// Whether `analyze_sql` can read a write in this call, the only verdict a
/// factory changes. An unreadable call is unanalyzable whatever its handle does.
fn may_explain(call: &EmbeddedSqlCall) -> bool {
    let mentions = no_mistakes_postgres_sql::statement_start::explain_may_execute;
    call.variants
        .iter()
        .any(|variant| mentions(&variant.sql_text))
        || call.sql_text.as_deref().is_some_and(mentions)
}

// Transaction boundaries and writes must be evaluated together while the AST
// is available. Binding ids keep the transaction state local to each executor.
fn deferred(facts: &EmbeddedSqlFileFacts) -> impl Iterator<Item = ((u32, u32), &EmbeddedSqlCall)> {
    let pending = &facts.pending_relative;
    let relative = pending
        .calls
        .iter()
        .filter_map(|call| Some((*pending.call_spans.get(&call.seq)?, &call.call)));
    let named = pending
        .typed
        .named_calls
        .values()
        .map(|(span, call)| (*span, call));
    relative.chain(named)
}

pub(crate) fn prepare(
    program: &Program<'_>,
    facts: &mut EmbeddedSqlFileFacts,
    options: &crate::EmbeddedSqlOptions,
) {
    let results = collect(program, facts, options);
    let spans: crate::fx::FxHashSet<_> = deferred(facts).map(|(span, _)| span).collect();
    if spans.is_empty() {
        facts.explain_write_rollback = results;
        return;
    }
    for result in results {
        if spans.contains(&result.call_span) {
            facts
                .pending_relative
                .typed
                .rollback
                .insert(result.call_span, result);
        } else {
            facts.explain_write_rollback.push(result);
        }
    }
}

pub fn collect(
    program: &Program<'_>,
    facts: &EmbeddedSqlFileFacts,
    options: &crate::EmbeddedSqlOptions,
) -> Vec<EmbeddedExplainRollback> {
    let mut call_map = FxHashMap::default();
    for (&span, call) in facts.call_spans.iter().zip(&facts.calls) {
        call_map.insert(span, call);
    }
    call_map.extend(deferred(facts));
    if call_map.is_empty() {
        return Vec::new();
    }
    let mut results = flow::analyze_program(program, &call_map);
    // The handle passes cost two more flow analyses, so run them only when a
    // configured factory could change a verdict.
    if options.track_explain_factory_handles && call_map.values().any(|call| may_explain(call)) {
        let dispose = options.track_explain_factory_disposal;
        handle_flow::attach(program, &call_map, &mut results, dispose);
    }
    results
}
