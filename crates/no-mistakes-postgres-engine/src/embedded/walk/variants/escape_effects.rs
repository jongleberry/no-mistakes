use super::super::ScopeVisitor;
use crate::embedded::bindings::callee_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, AssignmentOperator, AssignmentTarget, CallExpression,
    Expression, ObjectPropertyKind,
};
use oxc_ast_visit::Visit;

pub(in crate::embedded::walk) fn arguments<'c, 'a>(
    call: &'c CallExpression<'a>,
) -> Vec<&'c Expression<'a>> {
    call.arguments
        .iter()
        .filter_map(|argument| match argument {
            Argument::SpreadElement(spread) => Some(&spread.argument),
            argument => argument.as_expression(),
        })
        .collect()
}

/// Every value that `pending` hands over, also inside objects, arrays and
/// choices. A plain assignment comes before the value it assigns.
pub(in crate::embedded::walk) fn handed_values<'c, 'a>(
    mut pending: Vec<&'c Expression<'a>>,
) -> Vec<&'c Expression<'a>> {
    let mut found = Vec::new();
    while let Some(expression) = pending.pop() {
        let expression = unwrap_ts_wrappers(expression);
        match expression {
            Expression::ArrayExpression(array) => {
                pending.extend(array.elements.iter().filter_map(|element| match element {
                    ArrayExpressionElement::SpreadElement(spread) => Some(&spread.argument),
                    element => element.as_expression(),
                }));
            }
            Expression::ObjectExpression(object) => {
                pending.extend(
                    object
                        .properties
                        .iter()
                        .filter_map(|property| match property {
                            ObjectPropertyKind::ObjectProperty(property) => Some(&property.value),
                            ObjectPropertyKind::MethodProperty(_) => None,
                            ObjectPropertyKind::SpreadProperty(spread) => Some(&spread.argument),
                        }),
                );
            }
            Expression::ConditionalExpression(branch) => {
                pending.extend([&branch.consequent, &branch.alternate]);
            }
            Expression::LogicalExpression(branch) => {
                pending.extend([&branch.left, &branch.right]);
            }
            Expression::SequenceExpression(sequence) => {
                pending.extend(sequence.expressions.last());
            }
            Expression::AssignmentExpression(assignment)
                if assignment.operator == AssignmentOperator::Assign =>
            {
                found.push(expression);
                pending.push(&assignment.right);
            }
            _ => found.push(expression),
        }
    }
    found
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn visit_variant_guard<'a>(&mut self, expression: &Expression<'a>)
    where
        Self: Visit<'a>,
    {
        let previous = self
            .variant_guard_owner
            .replace(self.function_scopes.last().copied().unwrap_or(0));
        self.visit_expression(expression);
        self.variant_guard_owner = previous;
    }

    pub(super) fn escaped_builder_effect(
        &self,
        call: &CallExpression<'_>,
    ) -> Vec<(String, Option<std::num::NonZeroU32>)> {
        if self.known_builder_consumer(call) {
            return Vec::new();
        }
        let mut effects = Vec::new();
        for value in handed_values(arguments(call)) {
            if let Expression::AssignmentExpression(assignment) = value {
                if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assignment.left {
                    if let Some(identity) = self.builder_identity_for_init(&assignment.right) {
                        effects.push((id.name.to_string(), Some(identity)));
                    }
                }
                continue;
            }
            effects.extend(
                self.builder_result_names(value)
                    .into_iter()
                    .filter_map(|name| {
                        let binding = self.lookup(&name)?;
                        // SQL strings are copied by value. Only a tracked mutable
                        // statement object can escape through an unknown call.
                        (binding.initialized
                            && (binding.builder_identity.is_some()
                                || binding.variants.as_ref().is_some_and(|values| {
                                    values.iter().any(|value| value.fragment)
                                })))
                        .then_some((name, binding.builder_identity))
                    }),
            );
        }
        effects
    }

    pub(super) fn known_builder_consumer(&self, call: &CallExpression<'_>) -> bool {
        let callee = unwrap_ts_wrappers(&call.callee);
        // Relative candidates are recorded before their arguments escape, but
        // ownership is still unconfirmed here. A rejected owner can mutate a
        // builder, so only already-confirmed consumers preserve its variants.
        self.executor_alias_callee(&call.callee)
            || callee_name(call, self.bindings, self.scoped).is_some()
            || self.fresh_builder_call(call)
            || self.known_append_receiver(callee).is_some()
    }

    pub(in crate::embedded::walk) fn known_append_receiver<'a>(
        &self,
        callee: &'a Expression<'a>,
    ) -> Option<&'a Expression<'a>> {
        let receiver = match callee {
            Expression::StaticMemberExpression(member) if member.property.name == "append" => {
                &member.object
            }
            Expression::ComputedMemberExpression(member) if matches!(unwrap_ts_wrappers(&member.expression), Expression::StringLiteral(name) if name.value == "append") => {
                &member.object
            }
            _ => return None,
        };
        let known = self.builder_identity_for_init(receiver).is_some()
            || self.builder_result_names(receiver).iter().any(|name| {
                !self.returned_texts(name).is_empty()
                    || self.lookup(name).is_some_and(|binding| {
                        !binding.initialized && binding.sql_builder
                            || binding
                                .variants
                                .as_ref()
                                .is_some_and(|values| values.iter().any(|value| value.fragment))
                    })
            });
        known.then_some(receiver)
    }
}
