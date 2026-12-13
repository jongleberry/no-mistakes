use oxc_ast::ast::{AssignmentExpression, AssignmentTarget, CallExpression, Expression, Program};
use oxc_ast_visit::{walk, Visit};
use std::collections::{BTreeMap, BTreeSet};

/// Filter spread sources and check whether the previously resolved export was lost.
pub(super) fn filter_invalidates_export<'a>(
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
) -> bool {
    let count = bindings.len();
    exclude_written(program, bindings);
    bindings.len() != count && super::ast_nav::default_export_object(program, bindings).is_none()
}

// Initializers are not reliable spread sources once the binding or its
// properties have been written. Invalidate aliases of the same object too.
pub(crate) fn exclude_written(
    program: &Program<'_>,
    bindings: &mut BTreeMap<String, &Expression<'_>>,
) {
    filter_writes(program, bindings, false);
}

pub(super) fn filter_writes(
    program: &Program<'_>,
    bindings: &mut BTreeMap<String, &Expression<'_>>,
    name_only: bool,
) {
    if bindings.is_empty() {
        return;
    }
    let mut writes = Writes {
        name_only,
        ..Default::default()
    };
    writes.visit_program(program);
    let mut pending = writes.names.into_iter().collect::<Vec<_>>();
    while let Some(name) = pending.pop() {
        if let Some(Expression::Identifier(alias)) =
            bindings.remove(&name).map(Expression::get_inner_expression)
        {
            pending.push(alias.name.to_string());
        }
    }
}

#[derive(Default)]
struct Writes {
    names: BTreeSet<String>,
    name_only: bool,
}

fn affects_selection(object: &Expression<'_>, key: &str) -> bool {
    // Replacing an array element or truncating a list changes its membership.
    if key == "length" || key.parse::<usize>().is_ok() {
        return object
            .get_inner_expression()
            .as_member_expression()
            .is_none_or(|member| {
                member
                    .static_property_name()
                    .and_then(|name| name.as_str())
                    .is_none_or(|name| matches!(name, "projects" | "testMatch" | "testIgnore"))
            });
    }
    matches!(
        key,
        "projects"
            | "name"
            | "testDir"
            | "testMatch"
            | "testIgnore"
            | "baseURL"
            | "testIdAttribute"
            | "use"
    )
}

impl Writes {
    fn relevant(&self, object: &Expression<'_>, key: &str) -> bool {
        if self.name_only {
            return key == "name"
                && object
                    .get_inner_expression()
                    .as_member_expression()
                    .is_none();
        }
        affects_selection(object, key)
    }

    fn record(&mut self, expression: &Expression<'_>) {
        let mut value = expression.get_inner_expression();
        while let Some(member) = value.as_member_expression() {
            value = member.object().get_inner_expression();
        }
        if let Expression::Identifier(id) = value {
            self.names.insert(id.name.to_string());
        }
    }
}

impl<'a> Visit<'a> for Writes {
    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        match &assignment.left {
            AssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.names.insert(id.name.to_string());
            }
            // Writes to unrelated settings leave selection intact.
            AssignmentTarget::StaticMemberExpression(member)
                if self.relevant(&member.object, member.property.name.as_str()) =>
            {
                self.record(&member.object)
            }
            AssignmentTarget::ComputedMemberExpression(member)
                if member
                    .static_property_name()
                    .and_then(|key| key.as_str())
                    .is_none_or(|key| self.relevant(&member.object, key)) =>
            {
                self.record(&member.object)
            }
            _ => {}
        }
        walk::walk_assignment_expression(self, assignment);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(member) = call.callee.as_member_expression() {
            match member.static_property_name().and_then(|key| key.as_str()) {
                Some(
                    "push" | "pop" | "shift" | "unshift" | "splice" | "reverse" | "sort" | "fill",
                ) if self.relevant(member.object(), "length") => self.record(member.object()),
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
