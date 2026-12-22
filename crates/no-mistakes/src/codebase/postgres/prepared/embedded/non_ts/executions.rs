//! Rust SQLx execution selection and could-not-analyze recording.
use super::super::errors::record_parse_failure;
use super::{NonTsCalls, NonTsInput, PreparedPostgresFacts};
use crate::codebase::postgres_analysis::scans::EmbeddedSqlRuleScan;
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

/// A proven unbounded origin never ends as silence: when the composition
/// overflowed or the rendered text does not parse, the execution carries an
/// incomplete reason, recorded here as a could-not-analyze entry with the
/// file and line. Executor filtering already applied in `select`.
pub(super) fn record_incomplete(
    executions: &[RustSqlExecution],
    input: &NonTsInput<'_>,
    scans: &[EmbeddedSqlRuleScan],
    out: &mut PreparedPostgresFacts,
) {
    let mut seen = std::collections::BTreeSet::new();
    for execution in executions {
        let Some(reason) = &execution.incomplete else {
            continue;
        };
        if seen.insert((execution.line, reason.clone())) {
            record_parse_failure(
                out,
                input.path,
                input.rel,
                scans,
                format!("line {}: {reason}", execution.line),
            );
        }
    }
}
