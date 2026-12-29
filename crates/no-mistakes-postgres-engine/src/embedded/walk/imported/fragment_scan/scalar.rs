//! Positive evidence that a return cannot carry SQL.

use super::ReassignedNames;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, FormalParameters, TSType};

pub(super) struct Scalar<'v, 'a> {
    stable: &'v crate::fx::FxHashSet<u32>,
    reassigned: &'v ReassignedNames<'a>,
    params: &'v FormalParameters<'a>,
}

impl<'v, 'a> Scalar<'v, 'a> {
    pub(super) fn new(
        stable: &'v crate::fx::FxHashSet<u32>,
        reassigned: &'v ReassignedNames<'a>,
        params: &'v FormalParameters<'a>,
    ) -> Self {
        Self {
            stable,
            reassigned,
            params,
        }
    }

    // This proof is conditional on the call site excluding fragment inputs.
    pub(super) fn data(&self, expression: &Expression<'_>) -> bool {
        use oxc_ast::ast::ObjectPropertyKind;
        match unwrap_ts_wrappers(expression) {
            Expression::Identifier(id) => self.params.items.iter().any(|p| {
                p.initializer.is_none() && matches!(&p.pattern, BindingPattern::BindingIdentifier(param) if param.name == id.name)
            }),
            Expression::StaticMemberExpression(field) => self.data(&field.object),
            Expression::ObjectExpression(object) => object.properties.iter().all(|prop| {
                matches!(prop, ObjectPropertyKind::ObjectProperty(field) if !field.key.is_computed() && self.data(&field.value))
            }),
            Expression::ConditionalExpression(choice) => self.data(&choice.consequent) && self.data(&choice.alternate),
            _ => self.proven(expression),
        }
    }

    // Unknown calls, identifiers and containers can forward fragments from
    // another module even when this file has no SQL tag binding.
    pub(super) fn proven(&self, expression: &Expression<'_>) -> bool {
        match unwrap_ts_wrappers(expression) {
            Expression::BooleanLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::BinaryExpression(_)
            | Expression::UnaryExpression(_)
            | Expression::UpdateExpression(_) => true,
            Expression::ConditionalExpression(c) => {
                self.proven(&c.consequent) && self.proven(&c.alternate)
            }
            Expression::LogicalExpression(l) => self.proven(&l.left) && self.proven(&l.right),
            Expression::CallExpression(call) => match unwrap_ts_wrappers(&call.callee) {
                Expression::Identifier(id) => {
                    self.reassigned.intrinsic_conversion(id.name.as_str())
                }
                Expression::StaticMemberExpression(member) if member.property.name == "trim" => {
                    let Expression::Identifier(receiver) = unwrap_ts_wrappers(&member.object)
                    else {
                        return false;
                    };
                    self.params.items.iter().any(|p| {
                        matches!(&p.pattern, BindingPattern::BindingIdentifier(id) if id.name == receiver.name && self.stable.contains(&id.span.start))
                            && p.type_annotation.as_ref().is_some_and(|ty| matches!(ty.type_annotation, TSType::TSStringKeyword(_)))
                    })
                }
                _ => false,
            },
            _ => false,
        }
    }
}
