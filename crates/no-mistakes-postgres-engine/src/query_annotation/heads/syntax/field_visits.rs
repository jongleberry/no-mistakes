//! Exact non-optional `builder.text` and paired `builder.values` reads.
use super::{span, Syntax};
use oxc_ast::ast::CallExpression;

use crate::query_annotation::heads::syntax::field;
impl Syntax {
    pub(super) fn field_call(&mut self, call: &CallExpression<'_>) {
        let Some(first) = call.arguments.first().and_then(|arg| arg.as_expression()) else {
            return;
        };
        let Some((name, _)) = field(first, "text") else {
            return;
        };
        let Some(second) = call.arguments.get(1).and_then(|arg| arg.as_expression()) else {
            return;
        };
        if let Some((value_name, reference)) = field(second, "values") {
            if name == value_name {
                self.value_reads.insert(reference, span(call.span));
                if self.collect_helper_heads
                    && !call.optional
                    && (call.arguments.len() == 2
                        || (call.arguments.len() == 3
                            && call.arguments[2].as_expression().is_some()))
                {
                    self.record_result_calls.insert(span(call.span));
                    if call.arguments.len() == 3 {
                        self.record_options_calls.insert(span(call.span));
                    }
                }
            }
        }
    }
}
