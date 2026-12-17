use super::{head, span, Call, Head, Syntax};
use crate::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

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
        let first = value
            .arguments
            .first()
            .and_then(|argument| argument.as_expression());
        if let Expression::Identifier(callee) = unwrap_ts_wrappers(&value.callee) {
            if let Some(sql_index) = self.forwarded_sql_args.get(callee.name.as_str()).copied() {
                let forwarded = value
                    .arguments
                    .get(sql_index)
                    .and_then(|argument| argument.as_expression())
                    .map_or(Head::Unproven, head);
                self.forwarded_call_heads.insert(call_span, forwarded);
            }
        }
        self.calls.push(Call {
            span: call_span,
            head: first.map_or(Head::Unproven, head),
            context: self.assignments.context,
        });
    }
}
