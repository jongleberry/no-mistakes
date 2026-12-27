use super::super::members::Access;
use super::{Expression, ObjectPropertyKind, References};
use oxc_ast::ast::ArrowFunctionBody;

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
        let path = &[Some("next")];
        for property in properties {
            match property {
                ObjectPropertyKind::MethodProperty(method)
                    if method.key.static_name().is_none() && !method.value.generator =>
                {
                    self.follow_returns(&method.value, path, Access::Call);
                }
                ObjectPropertyKind::ObjectProperty(field) if field.key.static_name().is_none() => {
                    match field.value.get_inner_expression() {
                        Expression::FunctionExpression(func) if !func.generator => {
                            self.follow_returns(func, path, Access::Call);
                        }
                        Expression::ArrowFunctionExpression(arrow) => match &arrow.body {
                            ArrowFunctionBody::FunctionBody(block) => self.advance_returns(block),
                            body => {
                                if let Some(value) = body.as_expression() {
                                    self.descend(value, path, Access::Call);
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
