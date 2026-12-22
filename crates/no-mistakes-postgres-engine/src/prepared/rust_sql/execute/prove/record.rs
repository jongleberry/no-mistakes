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
    unconditional: bool,
    exec: Exec,
) {
    // Every execution keeps its own rendering and origins; nothing here overwrites
    // an earlier execution, and the shared call record stays exactly as collected.
    let range = waited.span().byte_range();
    let end = shape
        .generated
        .map(|generated| generated.end)
        .unwrap_or(range.end as u32);
    for text in shape.text.unwrap_or(&[]) {
        let Some(rendered) = super::super::text::render(text) else {
            continue;
        };
        calls.executions.push(RustSqlExecution {
            line: waited.span().start().line as u32,
            execution_range: (range.start as u32, end),
            callee: shape.callee.clone(),
            sql_text: rendered.sql,
            dynamic: rendered.dynamic,
            identifier_origins: rendered.origins,
            recovered_placeholder_positions: rendered.positions,
        });
    }
    let Some((index, call)) = calls.lookup(start) else {
        return;
    };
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
    let range = waited.span().byte_range();
    if (range.start as u32) > start {
        call.execution_range = (range.start as u32, range.end as u32);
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
