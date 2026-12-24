use super::leaves::literal_leaves;
use super::origin::{evaluated, literals};
use super::{Access, Resolver, StaticValue};
use oxc_ast::ast::{
    CallExpression, ChainElement, ComputedMemberExpression, Expression, IdentifierReference,
};
use oxc_syntax::operator::LogicalOperator;

/// Removes parentheses and TypeScript-only wrappers, which keep the value.
pub(super) fn unwrap<'e, 'a>(expression: &'e Expression<'a>) -> &'e Expression<'a> {
    match expression {
        Expression::ParenthesizedExpression(inner) => unwrap(&inner.expression),
        Expression::TSAsExpression(inner) => unwrap(&inner.expression),
        Expression::TSSatisfiesExpression(inner) => unwrap(&inner.expression),
        Expression::TSNonNullExpression(inner) => unwrap(&inner.expression),
        Expression::TSTypeAssertion(inner) => unwrap(&inner.expression),
        Expression::TSInstantiationExpression(inner) => unwrap(&inner.expression),
        _ => expression,
    }
}

impl<'a> Resolver<'_, 'a> {
    pub(super) fn expression(
        &mut self,
        expression: &Expression<'a>,
        access: &Access,
    ) -> Vec<StaticValue> {
        let expression = unwrap(expression);
        if let Expression::Identifier(identifier) = expression {
            return self.identifier(identifier, access);
        }
        match access {
            Access::Value => self.value(expression),
            Access::Call => self.function(expression),
            Access::Member(_) | Access::Members => self.object(expression, access),
        }
    }

    pub(super) fn identifier(
        &mut self,
        identifier: &IdentifierReference<'a>,
        access: &Access,
    ) -> Vec<StaticValue> {
        // Building the symbols is what fills `reference_id`.
        match self.symbol_of(identifier) {
            Some(symbol) => self.symbol(symbol, access),
            None if identifier.name == "undefined" => Vec::new(),
            None => self.unread(),
        }
    }

    fn value(&mut self, expression: &Expression<'a>) -> Vec<StaticValue> {
        match expression {
            Expression::StringLiteral(literal) => {
                vec![StaticValue::plain(
                    crate::ast::js_literal(literal).into_owned(),
                )]
            }
            Expression::ConditionalExpression(conditional) => {
                let mut values = self.expression(&conditional.consequent, &Access::Value);
                values.extend(self.expression(&conditional.alternate, &Access::Value));
                values
            }
            Expression::LogicalExpression(logical) => {
                // `a && b` is `a` only when `a` is falsy, so a named left side is not a value.
                let mut values = if logical.operator == LogicalOperator::And {
                    literal_leaves(&logical.left)
                } else {
                    self.expression(&logical.left, &Access::Value)
                };
                values.extend(self.expression(&logical.right, &Access::Value));
                values
            }
            Expression::StaticMemberExpression(member) => self.member(
                &member.object,
                Access::Member(member.property.name.to_string()),
            ),
            Expression::ComputedMemberExpression(member) => match unwrap(&member.expression) {
                Expression::StringLiteral(key) => self.member(
                    &member.object,
                    Access::Member(crate::ast::js_literal(key).into_owned()),
                ),
                _ => self.any_of(member),
            },
            Expression::CallExpression(call) => self.call(call),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => self.member(
                    &member.object,
                    Access::Member(member.property.name.to_string()),
                ),
                ChainElement::ComputedMemberExpression(member) => self.any_of(member),
                ChainElement::CallExpression(call) => self.call(call),
                _ => self.unread(),
            },
            // No string, and nothing that could be one.
            Expression::NullLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NumericLiteral(_) => Vec::new(),
            _ => self.unread(),
        }
    }

    /// Members of a named object only; `props.ids.save` stays unknown.
    fn member(&mut self, object: &Expression<'a>, access: Access) -> Vec<StaticValue> {
        match unwrap(object) {
            Expression::Identifier(identifier) => self.identifier(identifier, &access),
            _ => self.unread(),
        }
    }

    /// `MAP[key]`, which may be any member.
    fn any_of(&mut self, member: &ComputedMemberExpression<'a>) -> Vec<StaticValue> {
        let mut values = self.member(&member.object, Access::Members);
        if let Expression::Identifier(map) = unwrap(&member.object) {
            let source = self.binding_of(map);
            let site = self.file.place(member.span.start);
            evaluated(&mut values, &source, |_| site.clone());
        }
        values
    }

    fn call(&mut self, call: &CallExpression<'a>) -> Vec<StaticValue> {
        match unwrap(&call.callee) {
            Expression::Identifier(identifier) => {
                let mut values = self.identifier(identifier, &Access::Call);
                let function = self.binding_of(identifier);
                match literals(call) {
                    // An imported function is named by the file that declares it.
                    Some(arguments) => evaluated(&mut values, &function, |declarer| {
                        let name = if function.is_empty() {
                            declarer
                        } else {
                            &function
                        };
                        format!("{name}={arguments}")
                    }),
                    None => {
                        let site = self.file.place(call.span.start);
                        evaluated(&mut values, &function, |_| site.clone());
                    }
                }
                values
            }
            _ => self.unread(),
        }
    }
}
