use super::{expressions, write_targets, Expression, ImportCollector, Projection, ValueExpression};
use oxc_ast::ast::ChainElement;

impl ImportCollector {
    pub(super) fn callback_member_alternative(
        &self,
        expression: &Expression<'_>,
        preserve_nullishness: bool,
        projection: Projection,
    ) -> Option<ValueExpression> {
        match expressions::unwrap_value_wrappers(expression) {
            Expression::ComputedMemberExpression(member)
                if write_targets::static_key(&member.expression).is_none() =>
            {
                let receiver = self.callback_escape_value(&member.object);
                if matches!(projection, Projection::Invocation) {
                    return Some(ValueExpression::OpaqueMember(std::sync::Arc::new(receiver)));
                }
                if preserve_nullishness {
                    // The receiver is a potential callback source. A missing key
                    // can still produce undefined even when the receiver exists.
                    return Some(ValueExpression::Either(
                        std::sync::Arc::new(receiver),
                        std::sync::Arc::new(ValueExpression::Unknown),
                    ));
                }
                Some(receiver)
            }
            expr => {
                let (object, key) = static_member_parts(expr)?;
                let inner = self
                    .callback_alternative_inner(object, false, projection)
                    .or_else(|| {
                        let ordinary = self.value_expression(object);
                        self.callback_aggregate_alternative(object, &ordinary)
                    })?;
                Some(ValueExpression::Member(std::sync::Arc::new(inner), key))
            }
        }
    }
}

fn static_member_parts<'a>(expr: &'a Expression<'a>) -> Option<(&'a Expression<'a>, String)> {
    match expressions::unwrap_value_wrappers(expr) {
        Expression::StaticMemberExpression(member) => {
            Some((&member.object, member.property.name.to_string()))
        }
        Expression::ComputedMemberExpression(member) => {
            write_targets::static_key(&member.expression).map(|key| (&member.object, key))
        }
        _ => None,
    }
}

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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "callback_members_tests.rs"]
mod tests;
