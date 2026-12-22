use super::super::apply::Exec;
use super::super::index::Executions;
use super::Generated;
use crate::RustSqlExecution;
use syn::spanned::Spanned;
use syn::ExprAwait;

pub(crate) struct Shape<'a> {
    pub(crate) binds: Vec<Option<String>>,
    pub(crate) text: Option<&'a [super::super::text::Text]>,
    pub(crate) generated: Option<Generated>,
    /// The resolved SQLx function behind this query origin. `None` is a
    /// QueryBuilder execution, which has no SQLx function name.
    pub(crate) callee: Option<String>,
}

pub(crate) fn record(
    calls: &mut Executions<'_>,
    start: u32,
    shape: Shape<'_>,
    waited: &ExprAwait,
    function: u32,
    (unconditional, single_origin, ordering_only, discarded): (bool, bool, bool, bool),
    exec: Exec,
) {
    // Every execution keeps its own rendering and origins; nothing here overwrites
    // an earlier execution, and the shared call record stays exactly as collected.
    let range = waited.span().byte_range();
    let end = shape
        .generated
        .map(|generated| generated.end)
        .unwrap_or(range.end as u32);
    for text in if calls.record {
        shape.text.unwrap_or(&[])
    } else {
        &[][..]
    } {
        let renderings = super::super::text::render(text);
        for rendered in renderings {
            let incomplete = if text.may_hide_origin() {
                Some(format!(
                    "could not fully analyze this Rust SQL composition: more than {} branch alternatives reach one local",
                    super::super::text::ALTERNATIVE_LIMIT
                ))
            } else if !rendered.origins.is_empty()
                && crate::parse_postgres_sql(&rendered.sql).is_err()
            {
                Some(
                    "could not analyze the rendered Rust SQL text although an unbounded identifier origin is present: the composition does not parse"
                        .to_string(),
                )
            } else {
                None
            };
            calls.executions.push(RustSqlExecution {
                line: waited.span().start().line as u32,
                execution_range: (range.start as u32, end),
                callee: shape.callee.clone(),
                sql_text: rendered.sql,
                dynamic: rendered.dynamic,
                identifier_origins: rendered.origins,
                recovered_placeholder_positions: rendered.positions,
                incomplete,
            });
        }
    }
    let Some((index, call)) = calls.lookup(start) else {
        return;
    };
    let await_span = (range.start as u32, range.end as u32);
    if !discarded {
        if !call.await_ranges.contains(&await_span) {
            call.await_ranges.push(await_span);
        }
        if !single_origin {
            call.execution_escaped = true;
        }
    }
    if ordering_only {
        return;
    }
    if let Exec::Ambiguous { ids } = &exec {
        call.candidate_transactions.extend_from_slice(ids);
    }
    if call.execution_awaited {
        // A second await of the same origin is still an execution. Drop the single
        // transaction proof instead of toggling the annotation obligation off.
        call.forget_transaction();
        call.caller_transaction_id = None;
        call.execution_unconditional = false;
        call.bound_parameters.clear();
        return;
    }
    call.execution_awaited = true;
    call.execution_unconditional = unconditional && !matches!(exec, Exec::Ambiguous { .. });
    call.execution_scope = function;
    call.bound_parameters = shape.binds;
    if (range.start as u32) > start {
        call.execution_range = await_span;
    }
    match exec {
        Exec::Local { id, line } => {
            call.transaction_id = Some(id);
            call.transaction_line = Some(line);
            call.executor_transaction_known = true;
            calls.track(id, index);
        }
        Exec::Borrowed { id } => {
            call.caller_transaction_id = Some(id);
            calls.track(id, index);
        }
        Exec::Ambiguous { .. } => {
            call.forget_transaction();
            call.caller_transaction_id = None;
        }
        Exec::Unknown => {}
    }
}
