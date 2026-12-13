use oxc_ast::ast::{AssignmentExpression, AssignmentTarget, CallExpression, Expression, Program};
use oxc_ast_visit::{walk, Visit};
use std::collections::{BTreeMap, BTreeSet};

// Initializers are not reliable spread sources once the binding or its
// properties have been written. Invalidate aliases of the same object too.
pub(crate) fn exclude_written(
    program: &Program<'_>,
    bindings: &mut BTreeMap<String, &Expression<'_>>,
) {
    if bindings.is_empty() {
        return;
    }
    let mut writes = Writes::default();
    writes.visit_program(program);
    let mut pending = writes.0.into_iter().collect::<Vec<_>>();
    while let Some(name) = pending.pop() {
        if let Some(Expression::Identifier(alias)) =
            bindings.remove(&name).map(Expression::get_inner_expression)
        {
            pending.push(alias.name.to_string());
        }
    }
}

#[derive(Default)]
struct Writes(BTreeSet<String>);

impl Writes {
    fn record(&mut self, expression: &Expression<'_>) {
        let mut value = expression.get_inner_expression();
        while let Some(member) = value.as_member_expression() {
            value = member.object().get_inner_expression();
        }
        if let Expression::Identifier(id) = value {
            self.0.insert(id.name.to_string());
        }
    }
}

impl<'a> Visit<'a> for Writes {
    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        match &assignment.left {
            AssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.0.insert(id.name.to_string());
            }
            // Deadline evidence already records timeout writes independently.
            AssignmentTarget::StaticMemberExpression(member)
                if member.property.name != "timeout" =>
            {
                self.record(&member.object)
            }
            AssignmentTarget::ComputedMemberExpression(member) => self.record(&member.object),
            _ => {}
        }
        walk::walk_assignment_expression(self, assignment);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(member) = call.callee.as_member_expression() {
            match member.static_property_name().and_then(|key| key.as_str()) {
                Some(
                    "push" | "pop" | "shift" | "unshift" | "splice" | "reverse" | "sort" | "fill",
                ) => self.record(member.object()),
                Some("assign" | "defineProperty" | "defineProperties") => {
                    if let Some(target) = call.arguments.first().and_then(|arg| arg.as_expression())
                    {
                        self.record(target);
                    }
                }
                _ => {}
            }
        }
        walk::walk_call_expression(self, call);
    }
}
