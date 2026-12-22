//! Rust SQLx execution selection.
use super::NonTsCalls;
use no_mistakes_postgres_engine::{EmbeddedSqlOptions, RustSqlExecution};
use std::sync::Arc;

/// Executor selection applies to executions exactly as it does to the
/// ordinary calls in `select`. A QueryBuilder execution has no SQLx function
/// name (`callee` is `None`): nothing in `executorNames` could ever name it,
/// so it stays selected for every profile rather than vanishing silently.
pub(super) fn select(
    calls: Result<&Result<NonTsCalls, String>, &Arc<std::io::Error>>,
    profile: &EmbeddedSqlOptions,
) -> Vec<RustSqlExecution> {
    match calls {
        Ok(Ok(NonTsCalls::Embedded(_, _, executions))) => executions
            .iter()
            .filter(|execution| {
                execution
                    .callee
                    .as_ref()
                    .is_none_or(|callee| profile.executor_names.contains(callee))
            })
            .cloned()
            .collect(),
        _ => Vec::new(),
    }
}
