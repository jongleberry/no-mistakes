use super::super::{literal_object, property};
use super::{Choices, Collector, Shape, TestCall};
use oxc_ast::ast::CallExpression;
use oxc_span::GetSpan;

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn retry_arguments(
        &mut self,
        call: &'ast CallExpression<'ast>,
        kind: TestCall,
        choices: &Choices<'ast>,
    ) {
        let mut inherited = matches!(kind, TestCall::BunRetry);
        let label = if inherited {
            "Bun retry"
        } else {
            "Vitest retry"
        };
        for argument in call.arguments.iter().skip(1) {
            if let Some(retry) = argument
                .as_expression()
                .and_then(literal_object)
                .and_then(|object| property(object, "retry"))
            {
                inherited = false;
                self.property_retry(label, retry, None, choices);
            }
        }
        if inherited {
            self.record(Shape::BunDefault, call.callee.span(), None);
        }
    }
}
