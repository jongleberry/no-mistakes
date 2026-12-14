use super::{Mutation, Writes};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, CallExpression, IdentifierReference, NewExpression,
    SimpleAssignmentTarget, UnaryExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};

impl<'a> Visit<'a> for Writes<'_, '_> {
    fn visit_object_property_kind(&mut self, property: &oxc_ast::ast::ObjectPropertyKind<'a>) {
        if let oxc_ast::ast::ObjectPropertyKind::SpreadProperty(spread) = property {
            self.profile_read(&spread.argument);
        }
        walk::walk_object_property_kind(self, property);
    }

    fn visit_array_expression(&mut self, array: &oxc_ast::ast::ArrayExpression<'a>) {
        for element in &array.elements {
            if let Some(expression) = element.as_expression() {
                self.profile_read(expression);
            }
        }
        walk::walk_array_expression(self, array);
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assignment.left {
            if let (Some(alias), Some(target)) = (self.symbol(id), self.root(&assignment.right)) {
                self.aliases.entry(alias).or_default().push(target);
            }
        }
        walk::walk_assignment_expression(self, assignment);
    }

    fn visit_variable_declarator(&mut self, declaration: &VariableDeclarator<'a>) {
        if let Some(target) = declaration.init.as_ref().and_then(|expr| self.root(expr)) {
            self.bind_pattern(&declaration.id, target);
        }
        walk::walk_variable_declarator(self, declaration);
    }

    // Rebinding a parameter does not mutate the caller's object. Oxc also
    // marks shorthand destructuring and loop binding writes on the reference.
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if let Some(reference) = id.reference_id.get() {
            let reference = self.semantic.scoping().get_reference(reference);
            if reference.is_write() {
                if let Some(symbol) = reference.symbol_id() {
                    self.invalid.insert(symbol, Mutation::Write);
                }
            }
        }
    }

    // Assignments, destructuring leaves, loop targets and updates all visit this node.
    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        if let Some(member) = target.as_member_expression().or_else(|| {
            target
                .get_expression()?
                .get_inner_expression()
                .as_member_expression()
        }) {
            self.member_write(member);
        }
        walk::walk_simple_assignment_target(self, target);
    }

    fn visit_unary_expression(&mut self, expression: &UnaryExpression<'a>) {
        if expression.operator.is_delete() {
            if let Some(member) = expression.argument.get_member_expr() {
                self.member_write(member);
            }
        }
        walk::walk_unary_expression(self, expression);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.link_arguments(call);
        walk::walk_call_expression(self, call);
    }

    fn visit_new_expression(&mut self, call: &NewExpression<'a>) {
        self.unknown_arguments(&call.arguments);
        walk::walk_new_expression(self, call);
    }
}
