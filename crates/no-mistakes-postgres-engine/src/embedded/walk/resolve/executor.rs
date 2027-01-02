use super::super::super::{first_call_argument, EmbeddedSqlCall, EmbeddedSqlKind};
use super::{BindingState, ScopeVisitor};
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use oxc_ast::ast::{CallExpression, Expression};
mod bound_return;
mod legacy;
pub(super) mod variants;
pub(crate) fn executor_call(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    callee: String,
) -> EmbeddedSqlCall {
    executor_call_at(visitor, call, callee, 0)
}

pub(crate) fn dynamic_executor_call(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    callee: String,
) -> EmbeddedSqlCall {
    EmbeddedSqlCall {
        line: byte_offset_to_line(visitor.source, call.span.start as usize),
        callee,
        kind: EmbeddedSqlKind::Dynamic,
        ..Default::default()
    }
}

pub(crate) fn executor_call_at(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    callee: String,
    sql_index: usize,
) -> EmbeddedSqlCall {
    attribute_forms_limit(|| resolve_call_at(visitor, call, callee, sql_index))
}

/// One call's forms multiplication runs synchronously inside `resolve`. The
/// thread-local note is cleared before and read after, so an over-limit
/// statement stamps only the call whose own composition hit the limit, never
/// an unrelated dynamic call in the same file. The note is always consumed:
/// a nested resolution reads and clears its own hits first, and a hit this
/// call survives cannot belong to any outer scope.
fn attribute_forms_limit(resolve: impl FnOnce() -> EmbeddedSqlCall) -> EmbeddedSqlCall {
    crate::embedded::forms_limit::clear();
    let mut recovered = resolve();
    if crate::embedded::forms_limit::hit()
        && recovered.variants.is_empty()
        && (recovered.sql_text.is_none() || recovered.kind == EmbeddedSqlKind::Dynamic)
    {
        recovered.forms_limit_exceeded = true;
    }
    crate::embedded::forms_limit::clear();
    recovered
}

fn resolve_call_at(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    callee: String,
    sql_index: usize,
) -> EmbeddedSqlCall {
    let argument = crate::embedded::call_argument(call, sql_index).map(|arg| {
        let track_explain = visitor.executor_options.track_explain_write_rollback;
        let check_signal = visitor
            .reuse_signals
            .is_some_and(|signals| !signals.saw_member_query_text.get());
        if sql_index == 0 && (track_explain || check_signal) {
            let member_text = crate::embedded::member_query_text(call);
            if check_signal && member_text.is_some() {
                if let Some(signals) = visitor.reuse_signals {
                    signals.saw_member_query_text.set(true);
                }
            }
            if track_explain {
                return member_text.unwrap_or(arg);
            }
        }
        arg
    });
    if visitor.head_calls_only {
        return EmbeddedSqlCall {
            line: byte_offset_to_line(visitor.source, call.span.start as usize),
            callee,
            sql_text: argument
                .and_then(|argument| super::super::head_calls::text(argument, visitor)),
            kind: EmbeddedSqlKind::Dynamic,
            ..Default::default()
        };
    }
    if sql_index == 0 {
        if let Some(recovered) = super::builder_text::executor_call(visitor, call, &callee) {
            return recovered;
        }
    }
    let argument = argument.map(|arg| copy_text(visitor, arg).unwrap_or(arg));
    argument_call(visitor, call, callee, argument)
}

/// The call read as if `argument` were its SQL.
pub(crate) fn argument_call(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    callee: String,
    argument: Option<&Expression<'_>>,
) -> EmbeddedSqlCall {
    let mut recovered = legacy::legacy_executor_call(visitor, call, callee, argument);
    if let Some(argument) = argument {
        if super::super::variants::template::identifiers::expand(visitor, argument, &mut recovered)
        {
            return recovered;
        }
    }
    if recovered.variants.is_empty() {
        recovered.variants = argument
            .map(|argument| variants::argument(visitor, argument, recovered.kind))
            .unwrap_or_default();
    }
    // Dynamic alternatives can still lose their proof during projection.
    if recovered.kind == EmbeddedSqlKind::Dynamic {
        if let Some(argument) = argument {
            visitor.describe_input(&mut recovered, argument);
        }
    }
    if recovered.sql_text.is_none() && recovered.variants.is_empty() {
        if let Some(hole) = argument.and_then(|arg| bound_return::site(visitor, arg)) {
            recovered.sql_text = Some(hole);
            recovered.kind = EmbeddedSqlKind::Composed;
        }
    }
    recovered
}
pub(in crate::embedded::walk) fn executor_call_from_binding(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    callee: String,
    binding: &BindingState,
) -> EmbeddedSqlCall {
    attribute_forms_limit(|| {
        let line = byte_offset_to_line(visitor.source, call.span.start as usize);
        let (sql_text, recovered_placeholder_positions) = binding
            .sql
            .clone()
            .map(super::super::super::placeholders::publish_placeholders_with_positions)
            .map_or_else(
                || (None, Vec::new()),
                |(sql, positions)| (Some(sql), positions),
            );
        let variants = if matches!(
            binding.kind,
            EmbeddedSqlKind::Dynamic | EmbeddedSqlKind::Composed
        ) {
            variants::publish_for_argument(
                visitor,
                first_call_argument(call),
                binding.variants.clone(),
                binding.kind,
            )
        } else {
            Vec::new()
        };
        EmbeddedSqlCall {
            variants,
            line,
            callee,
            sql_text,
            kind: binding.kind,
            declaration_line: Some(binding.line),
            sql_source_positions: binding.sql_source_positions.clone(),
            recovered_placeholder_positions,
            ..Default::default()
        }
    })
}

fn copy_text<'e, 'a>(
    visitor: &ScopeVisitor<'_>,
    arg: &'e Expression<'a>,
) -> Option<&'e Expression<'a>> {
    use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
    let Expression::CallExpression(call) = unwrap_ts_wrappers(arg) else {
        return None;
    };
    let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if call.optional
        || visitor.shadowed_locally(&id.name)
        || !visitor
            .literal_objects
            .closed
            .domains
            .copy_streams
            .contains(id.name.as_str())
    {
        return None;
    }
    call.arguments.first()?.as_expression()
}
