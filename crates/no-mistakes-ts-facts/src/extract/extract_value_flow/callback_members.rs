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

    pub(super) fn conditional_callback_alternative(
        &self,
        value: &oxc_ast::ast::ConditionalExpression<'_>,
        preserve_nullishness: bool,
        projection: Projection,
    ) -> ValueExpression {
        if let Some(truthy) = crate::extract::literal_truthiness(&value.test) {
            let selected = if truthy {
                &value.consequent
            } else {
                &value.alternate
            };
            return self.callback_value(selected, preserve_nullishness, projection);
        }
        ValueExpression::Either(
            self.callback_arm(&value.consequent, preserve_nullishness, projection),
            self.callback_arm(&value.alternate, preserve_nullishness, projection),
        )
    }

    pub(super) fn logical_callback_alternative(
        &self,
        value: &oxc_ast::ast::LogicalExpression<'_>,
        preserve_nullishness: bool,
        projection: Projection,
    ) -> ValueExpression {
        if value.operator == oxc_syntax::operator::LogicalOperator::Coalesce {
            return ValueExpression::Nullish(
                self.callback_arm(&value.left, true, projection),
                self.callback_arm(&value.right, preserve_nullishness, projection),
            );
        }
        let op = if value.operator == oxc_syntax::operator::LogicalOperator::And {
            super::ShortCircuitOperator::And
        } else {
            super::ShortCircuitOperator::Or
        };
        if let Expression::BooleanLiteral(left) = expressions::unwrap_value_wrappers(&value.left) {
            let selected = match (op, left.value) {
                (super::ShortCircuitOperator::And, true)
                | (super::ShortCircuitOperator::Or, false) => &value.right,
                _ => &value.left,
            };
            return self.callback_value(selected, preserve_nullishness, projection);
        }
        ValueExpression::ShortCircuit(
            op,
            self.callback_arm(&value.left, true, projection),
            self.callback_arm(&value.right, preserve_nullishness, projection),
        )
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
        Expression::ArrayExpression(array) if matches!(projection, Projection::Invocation) => array
            .elements
            .iter()
            .filter_map(|item| item.as_expression())
            .any(contains),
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
            if let Some(truthy) = crate::extract::literal_truthiness(&value.test) {
                contains(if truthy {
                    &value.consequent
                } else {
                    &value.alternate
                })
            } else {
                contains(&value.consequent) || contains(&value.alternate)
            }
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
