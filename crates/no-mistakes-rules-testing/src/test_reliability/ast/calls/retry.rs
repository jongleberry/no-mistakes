use super::super::bindings::Runner;
use super::super::configs::RetryOverride;
use super::super::literal_object;
use super::{Choices, Collector, Shape, TestCall};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_span::GetSpan;

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn retry_arguments(
        &mut self,
        call: &'ast CallExpression<'ast>,
        kind: TestCall,
        choices: &Choices<'ast>,
    ) {
        if matches!(kind, TestCall::BunRetry) {
            self.bun_retry_arguments(call, choices);
            return;
        }
        for argument in call.arguments.iter().skip(1) {
            let Some(expression) = argument.as_expression() else {
                continue;
            };
            if let Some(options) = literal_object(expression) {
                self.property_retry("Vitest retry", options, choices);
            }
        }
    }

    fn bun_retry_arguments(&mut self, call: &'ast CallExpression<'ast>, choices: &Choices<'ast>) {
        let uncertain = |collector: &mut Self, span| {
            collector.record(Shape::BunDefaultUncertain, span, None);
        };
        let Some(second) = call.arguments.get(1) else {
            self.record(Shape::BunDefault, call.callee.span(), None);
            return;
        };
        let Some(third) = call.arguments.get(2) else {
            self.record(Shape::BunDefault, call.callee.span(), None);
            return;
        };
        let options = match self.argument_value_shape(second) {
            ValueShape::Function => third,
            ValueShape::Other => second,
            ValueShape::Unknown => match self.argument_value_shape(third) {
                ValueShape::Function => second,
                ValueShape::Other => third,
                ValueShape::Unknown => {
                    uncertain(self, second.span());
                    return;
                }
            },
        };
        match self.bun_options_override(options, choices) {
            RetryOverride::Absent => self.record(Shape::BunDefault, call.callee.span(), None),
            RetryOverride::Proven => {}
            RetryOverride::Uncertain => {
                self.record(Shape::BunDefaultUncertain, options.span(), None);
            }
        }
    }

    fn argument_value_shape(&self, argument: &'ast Argument<'ast>) -> ValueShape {
        let Some(expression) = argument.as_expression() else {
            return ValueShape::Unknown;
        };
        let resolved = self.resolve_const(expression);
        if self.local_function(resolved).is_some() {
            return ValueShape::Function;
        }
        match unwrap_ts_wrappers(resolved) {
            Expression::NumericLiteral(_) | Expression::ObjectExpression(_) => ValueShape::Other,
            _ => ValueShape::Unknown,
        }
    }

    fn bun_options_override(
        &mut self,
        argument: &'ast Argument<'ast>,
        choices: &Choices<'ast>,
    ) -> RetryOverride {
        let Some(expression) = argument.as_expression() else {
            return RetryOverride::Uncertain;
        };
        let resolved = self.resolve_const(expression);
        if numeric_timeout(resolved) || no_options(resolved) {
            return RetryOverride::Absent;
        }
        if let Some(options) = literal_object(expression) {
            self.property_retry("Bun retry", options, choices);
        }
        let configs = self.configs(expression, Runner::Bun);
        self.retry_override(&configs)
    }
}

enum ValueShape {
    Function,
    Other,
    Unknown,
}

fn numeric_timeout(expression: &Expression<'_>) -> bool {
    matches!(
        unwrap_ts_wrappers(expression),
        Expression::NumericLiteral(_)
    )
}

fn no_options(expression: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expression) {
        Expression::NullLiteral(_) | Expression::BooleanLiteral(_) => true,
        Expression::Identifier(identifier) => identifier.name == "undefined",
        _ => false,
    }
}
