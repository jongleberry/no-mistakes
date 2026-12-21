use super::super::apply::Exec;
use super::super::index::Executions;
use super::Generated;
use crate::EmbeddedSqlCall;
use syn::spanned::Spanned;
use syn::ExprAwait;

pub(crate) struct Shape<'a> {
    pub(crate) binds: Vec<Option<String>>,
    pub(crate) text: Option<&'a super::super::text::Text>,
    pub(crate) generated: Option<Generated>,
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
    let make = shape.generated.map(|generated| {
        let rendered = shape.text.and_then(super::super::text::render);
        move || EmbeddedSqlCall {
            execution_range: (start, generated.end),
            line: generated.line,
            callee: "query".to_string(),
            kind: if rendered.as_ref().is_some_and(|sql| sql.dynamic) {
                crate::EmbeddedSqlKind::Dynamic
            } else {
                crate::EmbeddedSqlKind::Inline
            },
            sql_text: rendered.as_ref().map(|sql| sql.sql.clone()),
            identifier_origins: rendered
                .as_ref()
                .map(|sql| sql.origins.clone())
                .unwrap_or_default(),
            recovered_placeholder_positions: rendered
                .as_ref()
                .map(|sql| sql.positions.clone())
                .unwrap_or_default(),
            ..Default::default()
        }
    });
    let (index, call) = if let Some(make) = make {
        calls.lookup_or_insert(start, make)
    } else {
        let Some(found) = calls.lookup(start) else {
            return;
        };
        found
    };
    if let Exec::Ambiguous { ids } = &exec {
        call.candidate_transactions.extend_from_slice(ids);
    }
    if let Some(rendered) = shape.text.and_then(super::super::text::render) {
        // One proven unbounded execution is enough for the finding. A later literal or
        // opaque rendering of the same helper does not make that earlier execution bounded.
        let keep_proven = call.execution_awaited && !call.identifier_origins.is_empty();
        if !keep_proven {
            call.sql_text = Some(rendered.sql);
            call.kind = if rendered.dynamic {
                crate::EmbeddedSqlKind::Dynamic
            } else {
                crate::EmbeddedSqlKind::Inline
            };
            call.identifier_origins = rendered.origins;
            call.recovered_placeholder_positions = rendered.positions;
        }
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
