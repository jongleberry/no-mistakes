use crate::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentTargetPropertyIdentifier, CallExpression, Expression, Program,
    SimpleAssignmentTarget, UpdateExpression,
};
use oxc_ast_visit::{walk, Visit};

pub(super) fn written<'a>(
    program: &Program<'_>,
    names: impl Iterator<Item = &'a str>,
) -> FxHashSet<String> {
    let mut writes = Writes {
        names: names.collect(),
        unstable: FxHashSet::default(),
    };
    writes.visit_program(program);
    writes.unstable
}

struct Writes<'a> {
    names: FxHashSet<&'a str>,
    unstable: FxHashSet<String>,
}

impl Writes<'_> {
    fn write(&mut self, name: &str) {
        if self.names.contains(name) {
            self.unstable.insert(name.to_string());
        }
    }
}

impl<'a> Visit<'a> for Writes<'_> {
    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = target {
            self.write(id.name.as_str());
        }
        walk::walk_simple_assignment_target(self, target);
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        target: &AssignmentTargetPropertyIdentifier<'a>,
    ) {
        self.write(target.binding.name.as_str());
        walk::walk_assignment_target_property_identifier(self, target);
    }

    fn visit_update_expression(&mut self, update: &UpdateExpression<'a>) {
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = &update.argument {
            self.write(id.name.as_str());
        }
        walk::walk_update_expression(self, update);
    }

    fn visit_unary_expression(&mut self, unary: &oxc_ast::ast::UnaryExpression<'a>) {
        if unary.operator.is_delete() {
            if let Expression::Identifier(id) = unwrap_ts_wrappers(&unary.argument) {
                self.write(id.name.as_str());
            }
        }
        walk::walk_unary_expression(self, unary);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if matches!(unwrap_ts_wrappers(&call.callee), Expression::Identifier(id) if id.name == "eval")
        {
            self.unstable
                .extend(self.names.iter().map(|name| (*name).to_string()));
        }
        walk::walk_call_expression(self, call);
    }
}
