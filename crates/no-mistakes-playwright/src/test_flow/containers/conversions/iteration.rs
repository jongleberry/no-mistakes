use super::super::implicit::Returns;
use super::{Expression, ObjectPropertyKind, References};
use oxc_ast::ast::ArrowFunctionBody;
use oxc_ast_visit::Visit;

impl<'ast> References<'_, '_, 'ast> {
    pub(in crate::test_flow::containers) fn iterate(&mut self, value: &Expression<'ast>) {
        match value.get_inner_expression() {
            // The iterator yields array elements without calling them.
            Expression::ArrayExpression(_) => {}
            Expression::ObjectExpression(object) => {
                self.literal_member(value.get_inner_expression(), Some("Symbol.iterator"), true);
                self.advance_iterator(&object.properties);
                for item in &object.properties {
                    if let ObjectPropertyKind::SpreadProperty(spread) = item {
                        self.iterate(&spread.argument);
                    }
                }
            }
            Expression::ConditionalExpression(choice) => {
                self.iterate(&choice.consequent);
                self.iterate(&choice.alternate);
            }
            Expression::LogicalExpression(choice) => {
                self.iterate(&choice.left);
                self.iterate(&choice.right);
            }
            Expression::CallExpression(call) if matches!(call.callee.get_inner_expression(), Expression::FunctionExpression(func) if func.generator) =>
            {
                self.record_target(&call.callee);
            }
            other => self.record_target(other),
        }
    }

    // An ordinary iterator factory returns a separate object. Consuming the
    // iterable calls next on that object without invoking its other methods.
    fn advance_iterator(&mut self, properties: &[ObjectPropertyKind<'ast>]) {
        self.method_results(properties, None, Self::advance);
    }

    fn advance(&mut self, value: &Expression<'ast>) {
        self.selected_target(value, vec![Some("next")]);
        if let Expression::ObjectExpression(object) = value.get_inner_expression() {
            self.method_results(&object.properties, Some("next"), Self::iterator_result);
        }
    }

    fn iterator_result(&mut self, value: &Expression<'ast>) {
        let value = value.get_inner_expression();
        self.literal_member(value, Some("done"), false);
        if let Expression::ObjectExpression(object) = value {
            if object.properties.iter().any(|item| matches!(item, ObjectPropertyKind::ObjectProperty(field)
                if field.key.is_specific_static_name("done") && matches!(field.value.get_inner_expression(), Expression::BooleanLiteral(flag) if flag.value))) {
                return;
            }
        }
        self.literal_member(value, Some("value"), false);
    }

    fn method_results(
        &mut self,
        properties: &[ObjectPropertyKind<'ast>],
        key: Option<&str>,
        consume: fn(&mut Self, &Expression<'ast>),
    ) {
        let matches = |key_name: &oxc_ast::ast::PropertyKey<'_>| {
            key_name
                .static_name()
                .is_none_or(|name| key.is_some_and(|key| name == key))
        };
        let body = |this: &mut Self, block: &oxc_ast::ast::FunctionBody<'ast>| {
            Returns(|value: &Expression<'ast>| consume(this, value)).visit_function_body(block);
        };
        for item in properties {
            match item {
                ObjectPropertyKind::MethodProperty(method)
                    if matches(&method.key) && !method.value.generator =>
                {
                    if let Some(block) = &method.value.body {
                        body(self, block);
                    }
                }
                ObjectPropertyKind::ObjectProperty(field) if matches(&field.key) => {
                    match field.value.get_inner_expression() {
                        Expression::FunctionExpression(func) if !func.generator => {
                            if let Some(block) = &func.body {
                                body(self, block);
                            }
                        }
                        Expression::ArrowFunctionExpression(arrow) => match &arrow.body {
                            ArrowFunctionBody::FunctionBody(block) => body(self, block),
                            expr => {
                                if let Some(value) = expr.as_expression() {
                                    consume(self, value);
                                }
                            }
                        },
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
}
