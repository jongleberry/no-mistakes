//! Every reference escapes unless consumed here as a known value read.
use super::function::Body;
use super::{fields, unwrap_ts_wrappers};
use oxc_ast::ast::{
    Argument, ArrayExpression, ArrayExpressionElement, CallExpression, Expression, ForOfStatement,
    IdentifierReference, UnaryExpression, UnaryOperator,
};
use oxc_ast_visit::{walk, Visit};

// A RegExp is a literal too, but it is an object with mutable state.
pub(super) fn primitive(value: &Expression<'_>) -> bool {
    let value = unwrap_ts_wrappers(value);
    value.is_literal() && !matches!(value, Expression::RegExpLiteral(_))
}

fn callback_hides_receiver(arg: Option<&Argument<'_>>) -> bool {
    let Some(expr) = arg.and_then(Argument::as_expression) else {
        return false;
    };
    let params = match unwrap_ts_wrappers(expr) {
        Expression::ArrowFunctionExpression(arrow) => &arrow.params,
        Expression::FunctionExpression(func) => &func.params,
        _ => return false,
    };
    params.items.len() < 3 && params.rest.is_none()
}

// Check the whole body before restricting static writes to a single expression.
// Passing the parameter itself on exposes it, even inside a reader's callback.
pub(super) fn reads_only(
    body: Body<'_>,
    param: &str,
    list: Option<&ArrayExpression<'_>>,
    scalar: impl Fn(&str) -> bool,
) -> bool {
    struct Uses<'s, F> {
        param: &'s str,
        list: bool,
        primitive_elements: bool,
        scalar: F,
        exposed: bool,
    }
    impl<'a, F: Fn(&str) -> bool> Visit<'a> for Uses<'_, F> {
        fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
            self.exposed |= id.name == self.param || id.name == "arguments";
        }

        fn visit_for_of_statement(&mut self, statement: &ForOfStatement<'a>) {
            self.visit_for_statement_left(&statement.left);
            if !self.primitive_elements || !statement.right.is_specific_id(self.param) {
                self.visit_expression(&statement.right);
            }
            self.visit_statement(&statement.body);
        }

        fn visit_array_expression_element(&mut self, element: &ArrayExpressionElement<'a>) {
            if matches!(element, ArrayExpressionElement::SpreadElement(spread)
                if self.primitive_elements && spread.argument.is_specific_id(self.param))
            {
                return;
            }
            walk::walk_array_expression_element(self, element);
        }

        fn visit_unary_expression(&mut self, unary: &UnaryExpression<'a>) {
            // Delete takes a reference, even through parentheses or a TS wrapper.
            if unary.operator == UnaryOperator::Delete {
                self.exposed = true;
            } else {
                self.visit_expression(&unary.argument);
            }
        }

        // Only skip value reads. Assignment targets still visit the receiver.
        fn visit_expression(&mut self, expr: &Expression<'a>) {
            if let Expression::StaticMemberExpression(member) = expr {
                if member.object.is_specific_id(self.param)
                    && (self.scalar)(member.property.name.as_str())
                {
                    return;
                }
            }
            if let Expression::ComputedMemberExpression(member) = expr {
                if self.primitive_elements
                    && member.object.is_specific_id(self.param)
                    && matches!(&member.expression, Expression::NumericLiteral(index)
                        if index.value >= 0.0 && index.value.fract() == 0.0)
                {
                    return;
                }
            }
            walk::walk_expression(self, expr);
        }

        fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
            if let Expression::StaticMemberExpression(method) = &call.callee {
                let name = method.property.name.as_str();
                if self.list && method.object.is_specific_id(self.param) {
                    let known_read = match name {
                        "includes" | "indexOf" | "join" => true,
                        "concat" | "slice" | "toSorted" => self.primitive_elements,
                        _ => {
                            self.primitive_elements
                                && fields::callback_receives_receiver(name)
                                && callback_hides_receiver(call.arguments.first())
                        }
                    };
                    if known_read {
                        return self.visit_arguments(&call.arguments);
                    }
                }
            }
            // A callee is not a plain element read. Walk the receiver even
            // when parentheses or a type assertion wrap the member.
            if let Expression::ComputedMemberExpression(member) = unwrap_ts_wrappers(&call.callee) {
                self.visit_computed_member_expression(member);
                return self.visit_arguments(&call.arguments);
            }
            walk::walk_call_expression(self, call);
        }
    }
    let mut uses = Uses {
        param,
        list: list.is_some(),
        // A shallow copy or a callback can hand out the same mutable element.
        primitive_elements: list.is_some_and(|array| {
            array
                .elements
                .iter()
                .all(|item| item.as_expression().is_some_and(primitive))
        }),
        scalar,
        exposed: false,
    };
    match body {
        Body::Block(body) => uses.visit_function_body(body),
        Body::Expression(expr) => uses.visit_expression(expr),
    }
    !uses.exposed
}
