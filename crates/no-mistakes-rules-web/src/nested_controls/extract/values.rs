//! Values that cannot contain a control, and the callback of an array literal.

use super::bindings::symbol;
use super::{props, Collector, Render};
use oxc_ast::ast::{
    ArrowFunctionBody, CallExpression, ChainElement, Expression, StaticMemberExpression,
};
use oxc_semantic::SymbolId;

impl Collector<'_, '_, '_> {
    pub(super) fn primitive(&self, expr: &Expression<'_>, item: Option<SymbolId>) -> bool {
        match expr.get_inner_expression() {
            Expression::Identifier(id) => symbol(self.scoping, id)
                .map_or(id.name == "undefined", |s| {
                    Some(s) == item || self.primitives.contains(&s)
                }),
            Expression::StaticMemberExpression(member) => self.scalar_field(member),
            Expression::ChainExpression(chain) => matches!(&chain.expression,
                ChainElement::StaticMemberExpression(member) if self.scalar_field(member)),
            Expression::LogicalExpression(choice) => {
                self.primitive(&choice.left, item) && self.primitive(&choice.right, item)
            }
            Expression::ConditionalExpression(c) => {
                self.primitive(&c.consequent, item) && self.primitive(&c.alternate, item)
            }
            Expression::BinaryExpression(_) | Expression::UnaryExpression(_) => true,
            other => props::is_safe_literal_child(other),
        }
    }

    fn scalar_field(&self, member: &StaticMemberExpression<'_>) -> bool {
        let Expression::Identifier(id) = &member.object else {
            return false;
        };
        symbol(self.scoping, id)
            .and_then(|sym| self.fields.get(&sym))
            .is_some_and(|fields| fields.contains(member.property.name.as_str()))
    }

    pub(super) fn hold_jsx(&mut self, sym: SymbolId, expr: &Expression<'_>) {
        if self.scoping.get_resolved_reference_ids(sym).len() == 1
            && matches!(
                expr.get_inner_expression(),
                Expression::JSXElement(_) | Expression::JSXFragment(_)
            )
        {
            let value = self.render(expr, None);
            self.held.insert(sym, value);
        }
    }

    pub(super) fn primitive_array(&self, expr: &Expression<'_>) -> bool {
        let Expression::ArrayExpression(array) = expr.get_inner_expression() else {
            return false;
        };
        !array.elements.is_empty()
            && array
                .elements
                .iter()
                .all(|v| v.as_expression().is_some_and(|e| self.primitive(e, None)))
    }

    // Only a fresh array proves this is the built-in list operation. A method
    // on an unknown receiver need not return its callback's result at all.
    pub(super) fn list(&self, call: &CallExpression<'_>) -> Option<Render> {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return None;
        };
        if call.optional || member.optional || member.property.name != "map" {
            return None;
        }
        let primitive_items = match member.object.get_inner_expression() {
            Expression::ArrayExpression(array)
                if array.elements.iter().any(|v| v.as_expression().is_some()) =>
            {
                self.primitive_array(&member.object)
            }
            Expression::Identifier(id)
                if symbol(self.scoping, id).is_some_and(|s| self.arrays.contains(&s)) =>
            {
                true
            }
            _ => return None,
        };
        let Expression::ArrowFunctionExpression(cb) = call.arguments.first()?.as_expression()?
        else {
            return None;
        };
        if cb.r#async {
            return None;
        }
        let item = cb
            .params
            .items
            .first()
            .filter(|p| p.initializer.is_none())
            .and_then(|p| match &p.pattern {
                oxc_ast::ast::BindingPattern::BindingIdentifier(id) => Some(id),
                _ => None,
            })
            .map(|id| id.symbol_id())
            .filter(|id| {
                cb.params.items.len() == 1
                    && cb.params.rest.is_none()
                    && !self.scoping.symbol_is_mutated(*id)
                    && primitive_items
            });
        Some(match &cb.body {
            ArrowFunctionBody::FunctionBody(body) => self.returns(body, item),
            other => self.render(other.as_expression()?, item),
        })
    }
}
