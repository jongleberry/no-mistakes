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
