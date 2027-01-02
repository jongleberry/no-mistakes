use super::{head, span, Call, Head, Syntax};
use crate::fx::FxHashSet;
use oxc_ast::ast::CallExpression;

impl Syntax {
    pub(in crate::query_annotation::heads) fn effective_head(
        &self,
        call: &Call,
        candidates: &FxHashSet<super::Span>,
    ) -> Head {
        if candidates.contains(&call.span) {
            self.forwarded_call_heads
                .get(&call.span)
                .copied()
                .unwrap_or(call.head)
        } else {
            call.head
        }
    }

    pub(super) fn record_call_head(&mut self, value: &CallExpression<'_>) {
        let call_span = span(value.span);
        // This only labels an unresolved argument list. It does not
        // establish executor identity or trust the contents of the array.
        if matches!(super::field(&value.callee, "apply"), Some(("Reflect", _))) {
            if let Some(oxc_ast::ast::Expression::Identifier(id)) = value
                .arguments
                .get(2)
                .and_then(|argument| argument.as_expression())
            {
                self.apply_arguments.insert(call_span, span(id.span));
            }
        }
        let first = value
            .arguments
            .first()
            .and_then(|argument| argument.as_expression());
        if let Some(sql_index) = self.forwarded_sql_slots.get(&call_span).copied() {
            let forwarded = if sql_index == crate::forwarding::REJECTED_FORWARDED_SQL_SLOT {
                Head::Unproven
            } else {
                value
                    .arguments
                    .get(sql_index)
                    .and_then(|argument| argument.as_expression())
                    .map_or(Head::Unproven, head)
            };
            self.forwarded_call_heads.insert(call_span, forwarded);
        }
        self.calls.push(Call {
            span: call_span,
            head: first.map_or(Head::Unproven, head),
            context: self.assignments.context,
        });
    }
}
