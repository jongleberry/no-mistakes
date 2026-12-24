use oxc_ast::ast::{
    Argument, AssignmentTarget, CallExpression, Expression, NewExpression, SimpleAssignmentTarget,
    TaggedTemplateExpression, UnaryOperator, UpdateExpression,
};
use oxc_ast_visit::{walk, Visit};

use crate::fx::FxHashSet;

// Index every potentially observable use, including writes. A plain length
// read is harmless only for an array, so keep it separate from other uses.
#[derive(Default)]
pub(super) struct BindingUses<'a> {
    observed: FxHashSet<&'a str>,
    length_reads: FxHashSet<&'a str>,
    ignored: Option<&'a str>,
    nested_callable: bool,
    disallowed_member_pos: bool,
}

impl<'a> BindingUses<'a> {
    pub(super) fn is_safe(&self, name: &str, array: bool) -> bool {
        !self.observed.contains(name) && (array || !self.length_reads.contains(name))
    }

    // Only the underlying binding gets the exception. Type assertions can
    // reference other bindings, as in (other as typeof loaders).length.
    fn visit_harmless_read(&mut self, expr: &Expression<'a>, length: bool) -> bool {
        let Expression::Identifier(id) = expr.get_inner_expression() else {
            return false;
        };
        let name = id.name.as_str();
        if length {
            self.length_reads.insert(name);
        }
        let previous = self.ignored.replace(name);
        self.visit_expression(expr);
        self.ignored = previous;
        true
    }

    fn visit_callee_expr(&mut self, expr: &Expression<'a>) {
        let prev = self.disallowed_member_pos;
        self.disallowed_member_pos = true;
        self.visit_expression(expr);
        self.disallowed_member_pos = prev;
    }

    // An argument is its own expression, also when its call is part of another
    // callee: `expect(loaders.length).toBe(1)` only reads the length.
    fn visit_call_arguments(&mut self, arguments: &[Argument<'a>]) {
        let prev = std::mem::replace(&mut self.disallowed_member_pos, false);
        for argument in arguments {
            self.visit_argument(argument);
        }
        self.disallowed_member_pos = prev;
    }
}

impl<'a> Visit<'a> for BindingUses<'a> {
    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        if self.ignored != Some(id.name.as_str()) {
            self.observed.insert(id.name.as_str());
        }
    }

    fn visit_static_member_expression(
        &mut self,
        member: &oxc_ast::ast::StaticMemberExpression<'a>,
    ) {
        if !self.nested_callable
            && !self.disallowed_member_pos
            && member.property.name == "length"
            && self.visit_harmless_read(&member.object, true)
        {
            return;
        }
        walk::walk_static_member_expression(self, member);
    }

    fn visit_expression_statement(&mut self, stmt: &oxc_ast::ast::ExpressionStatement<'a>) {
        if !self.nested_callable && self.visit_harmless_read(&stmt.expression, false) {
            return;
        }
        walk::walk_expression_statement(self, stmt);
    }

    fn visit_unary_expression(&mut self, unary: &oxc_ast::ast::UnaryExpression<'a>) {
        if !self.nested_callable
            && matches!(unary.operator, UnaryOperator::Void | UnaryOperator::Typeof)
            && self.visit_harmless_read(&unary.argument, false)
        {
            return;
        }
        let prev = self.disallowed_member_pos;
        if unary.operator == UnaryOperator::Delete {
            self.disallowed_member_pos = true;
        }
        walk::walk_unary_expression(self, unary);
        self.disallowed_member_pos = prev;
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.visit_callee_expr(&call.callee);
        if let Some(type_arguments) = &call.type_arguments {
            self.visit_ts_type_parameter_instantiation(type_arguments);
        }
        self.visit_call_arguments(&call.arguments);
    }

    fn visit_new_expression(&mut self, new_expr: &NewExpression<'a>) {
        self.visit_callee_expr(&new_expr.callee);
        if let Some(type_arguments) = &new_expr.type_arguments {
            self.visit_ts_type_parameter_instantiation(type_arguments);
        }
        self.visit_call_arguments(&new_expr.arguments);
    }

    fn visit_tagged_template_expression(&mut self, tagged: &TaggedTemplateExpression<'a>) {
        self.visit_callee_expr(&tagged.tag);
        if let Some(type_arguments) = &tagged.type_arguments {
            self.visit_ts_type_parameter_instantiation(type_arguments);
        }
        self.visit_template_literal(&tagged.quasi);
    }

    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        let prev = self.disallowed_member_pos;
        self.disallowed_member_pos = true;
        walk::walk_assignment_target(self, target);
        self.disallowed_member_pos = prev;
    }

    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        let prev = self.disallowed_member_pos;
        self.disallowed_member_pos = true;
        walk::walk_simple_assignment_target(self, target);
        self.disallowed_member_pos = prev;
    }

    fn visit_update_expression(&mut self, update: &UpdateExpression<'a>) {
        let prev = self.disallowed_member_pos;
        self.disallowed_member_pos = true;
        walk::walk_update_expression(self, update);
        self.disallowed_member_pos = prev;
    }

    fn visit_function(
        &mut self,
        function: &oxc_ast::ast::Function<'a>,
        flags: oxc_syntax::scope::ScopeFlags,
    ) {
        let prev = self.nested_callable;
        self.nested_callable = true;
        walk::walk_function(self, function, flags);
        self.nested_callable = prev;
    }

    fn visit_arrow_function_expression(
        &mut self,
        arrow: &oxc_ast::ast::ArrowFunctionExpression<'a>,
    ) {
        let prev = self.nested_callable;
        self.nested_callable = true;
        walk::walk_arrow_function_expression(self, arrow);
        self.nested_callable = prev;
    }

    fn visit_class(&mut self, class: &oxc_ast::ast::Class<'a>) {
        let prev = self.nested_callable;
        self.nested_callable = true;
        walk::walk_class(self, class);
        self.nested_callable = prev;
    }
}
