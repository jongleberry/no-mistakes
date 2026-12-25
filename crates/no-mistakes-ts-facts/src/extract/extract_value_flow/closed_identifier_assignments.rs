use super::{
    BindingPattern, Expression, IdentifierAssignment, IdentifierInitializer, ImportCollector,
    ValueExpression,
};
use crate::extract::TextOrigin;
use oxc_ast::ast::{AssignmentExpression, AssignmentTarget, VariableDeclarator};
use oxc_syntax::operator::AssignmentOperator;

impl ImportCollector {
    pub fn note_identifier_initializer(&mut self, declarator: &VariableDeclarator<'_>) {
        if !self.collect_identifier_provenance {
            return;
        }
        let BindingPattern::BindingIdentifier(identifier) = &declarator.id else {
            return;
        };
        let name = identifier.name.as_str();
        let scope = self
            .callee_binding_scope(name)
            .unwrap_or(self.current_lexical_scope_id());
        let value = if self
            .unreachable_value_binding_after
            .is_some_and(|at| declarator.span.start >= at)
        {
            ValueExpression::Unknown
        } else {
            declarator
                .init
                .as_ref()
                .map_or(ValueExpression::Undefined, |init| {
                    self.identifier_assignment_expression(init)
                })
        };
        let owner = self.current_function_id();
        let origin = declarator.init.as_ref().and_then(assigned_origin);
        self.identifier_initializers
            .entry(scope)
            .or_default()
            .insert(
                name.to_string(),
                IdentifierInitializer {
                    declared_at: declarator.span.start,
                    owner,
                    value,
                    origin,
                },
            );
    }

    pub fn identifier_assignment(
        &self,
        assignment: &AssignmentExpression<'_>,
    ) -> Option<Box<IdentifierAssignment>> {
        // `a += b` holds `b` too, and `a ||= b` holds either. Neither ends what
        // `a` held. Arithmetic gives a number, which says nothing here.
        let keeps =
            assignment.operator.is_logical() || assignment.operator == AssignmentOperator::Addition;
        if !self.collect_identifier_provenance || !(keeps || assignment.operator.is_assign()) {
            return None;
        }
        let AssignmentTarget::AssignmentTargetIdentifier(target) = &assignment.left else {
            return None;
        };
        let scope = self.callee_binding_scope(target.name.as_str())?;
        if scope == 0 && self.imported_bindings.contains(target.name.as_str()) {
            return None;
        }
        Some(Box::new(IdentifierAssignment {
            completed_at: assignment.span.end,
            owner: self.current_function_id(),
            unconditional: !keeps
                && !self.conditional_execution
                && !self.receiver_write_is_conditional
                && self.replacement_region.is_none(),
            value: self.identifier_assignment_expression(&assignment.right),
            origin: assigned_origin(&assignment.right),
            initial: None,
        }))
    }

    fn identifier_assignment_expression(&self, expression: &Expression<'_>) -> ValueExpression {
        use std::sync::Arc;
        let expression = crate::syntax_helpers::unwrap_ts_wrappers(expression);
        match expression {
            Expression::ObjectExpression(_)
            | Expression::ArrayExpression(_)
            | Expression::JSXElement(_)
            | Expression::JSXFragment(_)
            | Expression::ArrowFunctionExpression(_)
            | Expression::FunctionExpression(_) => ValueExpression::Unknown,
            Expression::TemplateLiteral(template) => ValueExpression::Derived(
                template
                    .expressions
                    .iter()
                    .map(|value| self.identifier_assignment_expression(value))
                    .collect::<Vec<_>>()
                    .into(),
            ),
            Expression::BinaryExpression(binary)
                if binary.operator == oxc_syntax::operator::BinaryOperator::Addition =>
            {
                ValueExpression::Derived(
                    vec![
                        self.identifier_assignment_expression(&binary.left),
                        self.identifier_assignment_expression(&binary.right),
                    ]
                    .into(),
                )
            }
            Expression::ConditionalExpression(value) => ValueExpression::Either(
                Arc::new(self.identifier_assignment_expression(&value.consequent)),
                Arc::new(self.identifier_assignment_expression(&value.alternate)),
            ),
            Expression::LogicalExpression(value) => ValueExpression::Either(
                Arc::new(self.identifier_assignment_expression(&value.left)),
                Arc::new(self.identifier_assignment_expression(&value.right)),
            ),
            Expression::AwaitExpression(value) => ValueExpression::Awaited(Arc::new(
                self.identifier_assignment_expression(&value.argument),
            )),
            Expression::StaticMemberExpression(value) => ValueExpression::Member(
                Arc::new(self.identifier_assignment_expression(&value.object)),
                value.property.name.to_string(),
            ),
            Expression::ComputedMemberExpression(value) => super::super::write_targets::static_key(
                &value.expression,
            )
            .map_or(ValueExpression::Unknown, |key| {
                ValueExpression::Member(
                    Arc::new(self.identifier_assignment_expression(&value.object)),
                    key,
                )
            }),
            Expression::SequenceExpression(value) => value
                .expressions
                .last()
                .map_or(ValueExpression::Unknown, |value| {
                    self.identifier_assignment_expression(value)
                }),
            _ => self.value_expression(expression),
        }
    }

    pub fn note_identifier_assignment(
        &mut self,
        assignment: &AssignmentExpression<'_>,
        start: usize,
        value: Option<Box<IdentifierAssignment>>,
    ) {
        let Some(mut value) = value else { return };
        if let Some(write) = self.value_flow.identifier_writes[start..]
            .iter_mut()
            .find(|write| write.at == assignment.span.start && write.members.is_empty())
        {
            value.initial = self
                .identifier_initializers
                .get_mut(&write.scope)
                .and_then(|names| names.remove(write.name.as_str()))
                .map(Box::new);
            write.assigned = Some(value);
        }
    }
}

/// The literal parts of an assigned value, in the order that
/// `identifier_assignment_expression` keeps them.
fn assigned_origin(expression: &Expression<'_>) -> Option<TextOrigin> {
    let expression = crate::syntax_helpers::unwrap_ts_wrappers(expression);
    if super::super::templates::literal_argument(expression) {
        return Some(TextOrigin {
            literal: true,
            ..Default::default()
        });
    }
    let operands: Vec<&Expression<'_>> = match expression {
        Expression::TemplateLiteral(template) => template.expressions.iter().collect(),
        Expression::BinaryExpression(binary) => vec![&binary.left, &binary.right],
        Expression::ConditionalExpression(value) => vec![&value.consequent, &value.alternate],
        Expression::LogicalExpression(value) => vec![&value.left, &value.right],
        Expression::SequenceExpression(value) => {
            return value.expressions.last().and_then(assigned_origin)
        }
        _ => return None,
    };
    let parts: Vec<_> = operands.into_iter().map(assigned_origin).collect();
    parts.iter().any(Option::is_some).then_some(TextOrigin {
        parts,
        ..Default::default()
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "identifier_provenance_demand_tests.rs"]
mod tests;
