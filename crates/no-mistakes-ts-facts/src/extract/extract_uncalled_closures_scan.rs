use oxc_ast::ast::{
    AssignmentTarget, CallExpression, Expression, NewExpression, SimpleAssignmentTarget,
    TaggedTemplateExpression, UnaryOperator, UpdateExpression,
};
use oxc_ast_visit::{walk, Visit};

pub(super) struct BindingSafetyScanner<'a> {
    name: &'a str,
    allow_array_length: bool,
    nested_callable: bool,
    disallowed_member_pos: bool,
    safe: bool,
}

impl<'a> BindingSafetyScanner<'a> {
    pub(super) fn new(name: &'a str, allow_array_length: bool) -> Self {
        Self {
            name,
            allow_array_length,
            nested_callable: false,
            disallowed_member_pos: false,
            safe: true,
        }
    }

    pub(super) fn is_safe(&self) -> bool {
        self.safe
    }

    fn visit_callee_expr(&mut self, expr: &Expression<'a>) {
        let prev = self.disallowed_member_pos;
        self.disallowed_member_pos = true;
        self.visit_expression(expr);
        self.disallowed_member_pos = prev;
    }
}

impl<'a> Visit<'a> for BindingSafetyScanner<'a> {
    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        if id.name == self.name {
            self.safe = false;
        }
    }

    fn visit_static_member_expression(
        &mut self,
        member: &oxc_ast::ast::StaticMemberExpression<'a>,
    ) {
        if !self.safe {
            return;
        }
        if !self.nested_callable
            && !self.disallowed_member_pos
            && self.allow_array_length
            && member.property.name == "length"
            && matches!(
                crate::syntax_helpers::unwrap_ts_wrappers(&member.object),
                Expression::Identifier(id) if id.name == self.name
            )
        {
            return;
        }
        walk::walk_static_member_expression(self, member);
    }

    fn visit_expression_statement(&mut self, stmt: &oxc_ast::ast::ExpressionStatement<'a>) {
        if !self.safe {
            return;
        }
        if !self.nested_callable
            && matches!(
                crate::syntax_helpers::unwrap_ts_wrappers(&stmt.expression),
                Expression::Identifier(id) if id.name == self.name
            )
        {
            return;
        }
        walk::walk_expression_statement(self, stmt);
    }

    fn visit_unary_expression(&mut self, unary: &oxc_ast::ast::UnaryExpression<'a>) {
        if !self.safe {
            return;
        }
        if !self.nested_callable
            && matches!(unary.operator, UnaryOperator::Void | UnaryOperator::Typeof)
            && matches!(
                crate::syntax_helpers::unwrap_ts_wrappers(&unary.argument),
                Expression::Identifier(id) if id.name == self.name
            )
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
        if !self.safe {
            return;
        }
        self.visit_callee_expr(&call.callee);
        if let Some(type_arguments) = &call.type_arguments {
            self.visit_ts_type_parameter_instantiation(type_arguments);
        }
        for arg in &call.arguments {
            self.visit_argument(arg);
        }
    }

    fn visit_new_expression(&mut self, new_expr: &NewExpression<'a>) {
        if !self.safe {
            return;
        }
        self.visit_callee_expr(&new_expr.callee);
        if let Some(type_arguments) = &new_expr.type_arguments {
            self.visit_ts_type_parameter_instantiation(type_arguments);
        }
        for arg in &new_expr.arguments {
            self.visit_argument(arg);
        }
    }

    fn visit_tagged_template_expression(&mut self, tagged: &TaggedTemplateExpression<'a>) {
        if !self.safe {
            return;
        }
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
