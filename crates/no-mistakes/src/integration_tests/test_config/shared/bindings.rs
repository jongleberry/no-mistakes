use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentTarget, AssignmentTargetPropertyIdentifier, AssignmentTargetPropertyProperty,
    AssignmentTargetWithDefault, BindingPattern, Expression, FunctionBody, Program,
    SimpleAssignmentTarget, Statement,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::BTreeSet;

pub(in crate::integration_tests) fn binding_pattern_names(
    pattern: &BindingPattern<'_>,
) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    collect_binding_names(pattern, &mut names);
    names
}

pub(in crate::integration_tests) fn declared_body_binding_names(
    body: &FunctionBody<'_>,
) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for statement in &body.statements {
        if let Statement::VariableDeclaration(declaration) = statement {
            for declarator in &declaration.declarations {
                collect_binding_names(&declarator.id, &mut names);
            }
        }
    }
    names
}

pub(in crate::integration_tests) fn reassigned_program_names(
    program: &Program<'_>,
) -> BTreeSet<String> {
    let mut writes = ReassignedNames(BTreeSet::new());
    writes.visit_program(program);
    writes.0
}

fn collect_binding_names(pattern: &BindingPattern<'_>, out: &mut BTreeSet<String>) {
    match pattern {
        BindingPattern::BindingIdentifier(identifier) => {
            out.insert(identifier.name.to_string());
        }
        BindingPattern::ObjectPattern(object) => {
            for property in &object.properties {
                collect_binding_names(&property.value, out);
            }
            if let Some(rest) = &object.rest {
                collect_binding_names(&rest.argument, out);
            }
        }
        BindingPattern::ArrayPattern(array) => {
            for element in array.elements.iter().filter_map(|e| e.as_binding_pattern()) {
                collect_binding_names(element, out);
            }
            if let Some(rest) = &array.rest {
                collect_binding_names(&rest.argument, out);
            }
        }
        BindingPattern::AssignmentPattern(assignment) => {
            collect_binding_names(&assignment.left, out);
        }
    }
}

struct ReassignedNames(BTreeSet<String>);
impl<'a> Visit<'a> for ReassignedNames {
    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        TargetNames(&mut self.0).visit_assignment_target(target);
        walk::walk_assignment_target(self, target);
    }
    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        TargetNames(&mut self.0).visit_simple_assignment_target(target);
        walk::walk_simple_assignment_target(self, target);
    }
}

struct TargetNames<'a>(&'a mut BTreeSet<String>);
impl<'a> Visit<'a> for TargetNames<'_> {
    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        match target {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(identifier) => {
                self.0.insert(identifier.name.to_string());
            }
            SimpleAssignmentTarget::StaticMemberExpression(member) => {
                insert_root_identifier(&member.object, self.0);
            }
            SimpleAssignmentTarget::ComputedMemberExpression(member) => {
                insert_root_identifier(&member.object, self.0);
            }
            other => {
                if let Some(expr) = ts_wrapped_target_expression(other) {
                    insert_root_identifier(expr, self.0);
                }
            }
        }
    }
    fn visit_assignment_target_property_identifier(
        &mut self,
        property: &AssignmentTargetPropertyIdentifier<'a>,
    ) {
        self.0.insert(property.binding.name.to_string());
    }
    fn visit_assignment_target_property_property(
        &mut self,
        property: &AssignmentTargetPropertyProperty<'a>,
    ) {
        self.visit_assignment_target_maybe_default(&property.binding);
    }
    fn visit_assignment_target_with_default(&mut self, target: &AssignmentTargetWithDefault<'a>) {
        self.visit_assignment_target(&target.binding);
    }
}

fn ts_wrapped_target_expression<'a>(
    target: &'a SimpleAssignmentTarget<'a>,
) -> Option<&'a Expression<'a>> {
    match target {
        SimpleAssignmentTarget::TSAsExpression(ts) => Some(&ts.expression),
        SimpleAssignmentTarget::TSSatisfiesExpression(ts) => Some(&ts.expression),
        SimpleAssignmentTarget::TSNonNullExpression(ts) => Some(&ts.expression),
        SimpleAssignmentTarget::TSTypeAssertion(ts) => Some(&ts.expression),
        _ => None,
    }
}

fn insert_root_identifier<'a>(mut expression: &'a Expression<'a>, out: &mut BTreeSet<String>) {
    loop {
        match unwrap_ts_wrappers(expression) {
            Expression::Identifier(identifier) => {
                out.insert(identifier.name.to_string());
                break;
            }
            Expression::StaticMemberExpression(member) => expression = &member.object,
            Expression::ComputedMemberExpression(member) => expression = &member.object,
            _ => break,
        }
    }
}
