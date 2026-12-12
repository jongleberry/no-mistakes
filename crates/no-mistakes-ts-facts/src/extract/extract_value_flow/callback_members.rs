use super::{expressions, write_targets, Expression, Projection};
use oxc_ast::ast::ChainElement;

pub(super) fn has_dynamic_member(expression: &Expression<'_>, projection: Projection) -> bool {
    let contains = |child| has_dynamic_member(child, projection);
    match expressions::unwrap_value_wrappers(expression) {
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::ComputedMemberExpression(member) => {
                write_targets::static_key(&member.expression).is_none() || contains(&member.object)
            }
            ChainElement::StaticMemberExpression(member) => contains(&member.object),
            _ => false,
        },
        Expression::ComputedMemberExpression(member) => {
            write_targets::static_key(&member.expression).is_none() || contains(&member.object)
        }
        Expression::StaticMemberExpression(member) => contains(&member.object),
        // The queue rule inspects fallback arms itself. Only invocation
        // facts need to distinguish a property from its receiver under await.
        Expression::AwaitExpression(value) if matches!(projection, Projection::Invocation) => {
            contains(&value.argument)
        }
        Expression::ConditionalExpression(value) => {
            contains(&value.consequent) || contains(&value.alternate)
        }
        Expression::LogicalExpression(value) => contains(&value.left) || contains(&value.right),
        Expression::SequenceExpression(sequence) => {
            sequence.expressions.last().is_some_and(contains)
        }
        _ => false,
    }
}
