use super::leaves::literal_leaves;
use super::{Access, Resolver};
use oxc_ast::ast::{ChainElement, Expression, IdentifierReference};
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
    ) -> Vec<String> {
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
    ) -> Vec<String> {
        // Building the symbols is what fills `reference_id`.
        let scoping = self.file.semantic().scoping();
        let symbol = identifier
            .reference_id
            .get()
            .and_then(|reference| scoping.get_reference(reference).symbol_id());
        match symbol {
            Some(symbol) => self.symbol(symbol, access),
            None if identifier.name == "undefined" => Vec::new(),
            None => self.unread(),
        }
    }

    fn value(&mut self, expression: &Expression<'a>) -> Vec<String> {
        match expression {
            Expression::StringLiteral(literal) => {
                vec![crate::ast::js_literal(literal).into_owned()]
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
            Expression::ComputedMemberExpression(member) => {
                let access = match unwrap(&member.expression) {
                    Expression::StringLiteral(key) => {
                        Access::Member(crate::ast::js_literal(key).into_owned())
                    }
                    _ => Access::Members,
                };
                self.member(&member.object, access)
            }
            Expression::CallExpression(call) => self.call(&call.callee),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => self.member(
                    &member.object,
                    Access::Member(member.property.name.to_string()),
                ),
                ChainElement::ComputedMemberExpression(member) => {
                    self.member(&member.object, Access::Members)
                }
                ChainElement::CallExpression(call) => self.call(&call.callee),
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
    fn member(&mut self, object: &Expression<'a>, access: Access) -> Vec<String> {
        match unwrap(object) {
            Expression::Identifier(identifier) => self.identifier(identifier, &access),
            _ => self.unread(),
        }
    }

    fn call(&mut self, callee: &Expression<'a>) -> Vec<String> {
        match unwrap(callee) {
            Expression::Identifier(identifier) => self.identifier(identifier, &Access::Call),
            _ => self.unread(),
        }
    }
}
