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
