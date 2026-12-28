use super::super::{literal_object, property};
use super::{Choices, Collector, Shape, TestCall};
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{CallExpression, ObjectExpression, ObjectPropertyKind};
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
        for (position, argument) in call.arguments.iter().skip(1).enumerate() {
            let Some(expression) = argument.as_expression() else {
                if position > 0 {
                    inherited = false;
                }
                continue;
            };
            if let Some(options) = literal_object(expression) {
                if property(options, "retry").is_some() || uncertain_retry_override(options) {
                    inherited = false;
                }
                self.property_retry(label, options, choices);
            } else if position > 0 {
                inherited = false;
            }
        }
        if inherited {
            self.record(Shape::BunDefault, call.callee.span(), None);
        }
    }
}

fn uncertain_retry_override(options: &ObjectExpression<'_>) -> bool {
    options.properties.iter().any(|entry| match entry {
        ObjectPropertyKind::SpreadProperty(_) => true,
        ObjectPropertyKind::ObjectProperty(property) => property_key_name(&property.key).is_none(),
        ObjectPropertyKind::MethodProperty(property) => property_key_name(&property.key).is_none(),
    })
}
