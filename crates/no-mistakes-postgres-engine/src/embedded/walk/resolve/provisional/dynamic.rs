use super::super::{executor, ScopeVisitor};
use oxc_ast::ast::CallExpression;

pub(super) fn push_dynamic_confirmed(
    visitor: &mut ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    callee: String,
) {
    let seq = visitor.next_seq;
    visitor.next_seq += 1;
    if visitor.track_order {
        visitor.confirmed_order.push(seq);
    }
    let mut recovered = executor::dynamic_executor_call(visitor, call, callee);
    super::super::super::transaction::annotate(visitor, call, &mut recovered, false);
    visitor.calls.push(recovered);
    visitor.call_spans.push((call.span.start, call.span.end));
    visitor.note_executor_call(call);
}

/// A named import may instead be an ordinary SQL builder or lock helper.
/// Keep its speculative call out of executor bookkeeping until the export
/// is proven, so it cannot hide helper calls or alter baseline fingerprints.
pub(super) fn defer_named(visitor: &mut ScopeVisitor<'_>, call: &CallExpression<'_>, name: &str) {
    let mut recovered = executor::executor_call(visitor, call, name.to_owned());
    super::super::super::transaction::annotate(visitor, call, &mut recovered, false);
    visitor.record_query_text(call, &recovered, 0);
    let span = (call.span.start, call.span.end);
    visitor
        .member_query_proof
        .typed
        .named_calls
        .insert(visitor.next_seq, (span, recovered));
    visitor.next_seq += 1;
}
