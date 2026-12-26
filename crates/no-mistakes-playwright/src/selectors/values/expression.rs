use super::key::Key;
use super::leaves::{literal_leaves, string_of};
use super::origin::{at_most, evaluated, literals};
use super::{Access, Resolver, StaticValue};
use no_mistakes_ts_analysis::playwright_selectors::Certainty;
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
        let mut values = match access {
            Access::Value => self.value(expression),
            Access::Call => self.function(expression),
            Access::Member(_) | Access::Key(_) | Access::Members => self.object(expression, access),
        };
        // JSX collection keeps readable alternatives. Locators require a
        // definite value, even when the other branch gave no strings.
        if self.gap
            || matches!(
                expression,
                Expression::ConditionalExpression(_)
                    | Expression::LogicalExpression(_)
                    | Expression::ComputedMemberExpression(_)
                    | Expression::CallExpression(_)
                    | Expression::ChainExpression(_)
            )
        {
            for value in &mut values {
                value.conditional = true;
            }
        }
        values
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
        if let Some(text) = string_of(expression) {
            return vec![StaticValue::plain(text)];
        }
        match expression {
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
            Expression::ComputedMemberExpression(member) => self.computed(member),
            Expression::CallExpression(call) => self.call(call),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => self.member(
                    &member.object,
                    Access::Member(member.property.name.to_string()),
                ),
                ChainElement::ComputedMemberExpression(member) => self.computed(member),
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

    /// `MAP["key"]` is one member, with or without `?.`.
    fn computed(&mut self, member: &ComputedMemberExpression<'a>) -> Vec<StaticValue> {
        match self.key(&member.expression) {
            Key::One(key) => self.member(&member.object, Access::Key(key)),
            Key::Elsewhere => {
                let mut values = self.any_of(member);
                at_most(&mut values, Certainty::OneOf);
                values
            }
            Key::Any => self.any_of(member),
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
