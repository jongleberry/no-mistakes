use super::super::super::literals::unwrap_ast;
use super::replay::BackEdgeReplay;
use super::replay_args::{replay_arg_keys, replay_single_key};
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, AssignmentTarget, BreakStatement,
    CallExpression, Class, ConditionalExpression, ContinueStatement, DoWhileStatement, Expression,
    ForInStatement, ForOfStatement, ForStatement, Function, IfStatement, LogicalExpression,
    ReturnStatement, Statement, SwitchStatement, ThrowStatement, TryStatement, UnaryExpression,
    UpdateExpression, VariableDeclarator, WhileStatement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

impl<'a> Visit<'a> for BackEdgeReplay<'_> {
    fn visit_statement(&mut self, stmt: &Statement<'a>) {
        if self.state.live {
            walk::walk_statement(self, stmt);
        }
    }

    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    fn visit_class(&mut self, _: &Class<'a>) {}

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.visit_expression(&call.callee);
        let callee_binding = match unwrap_ast(&call.callee) {
            Expression::Identifier(id) => self.flow.timers.declaration(id),
            _ => None,
        };
        for arg in call.arguments.iter().filter_map(|a| a.as_expression()) {
            let carried = replay_arg_keys(self.flow, &self.state.keys, arg);
            self.visit_expression(arg);
            if let Some(binding) = callee_binding {
                for key in carried {
                    if self.tracked.contains(&key)
                        && !self.state.absent.contains(&key)
                        && self.flow.timers.same_binding_at(key, binding)
                    {
                        self.received.insert(key);
                        self.state.passed.insert(key);
                    }
                }
            }
        }
    }

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if let Some(init) = &decl.init {
            self.visit_expression(init);
        }
        let val = decl
            .init
            .as_ref()
            .and_then(|init| replay_single_key(self.flow, &self.state.keys, init));
        for id in decl.id.get_binding_identifiers() {
            let binding = self.flow.timers.binding_id(id.span.start);
            self.state.keys.remove(&binding);
        }
        if let (oxc_ast::ast::BindingPattern::BindingIdentifier(id), Some(entry)) = (&decl.id, val)
        {
            let binding = self.flow.timers.binding_id(id.span.start);
            if self.flow.cursor_flow.can_track(binding) {
                self.state.keys.insert(binding, entry);
            }
        }
    }

    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        if let Some(member) = expr.left.as_member_expression() {
            self.visit_expression(member.object());
            self.visit_expression(&expr.right);
            self.clear_member(member.object());
            return;
        }
        self.visit_expression(&expr.right);
        let AssignmentTarget::AssignmentTargetIdentifier(id) = &expr.left else {
            self.clear_target_bindings(&expr.left);
            return;
        };
        let Some(binding) = self.flow.timers.binding_at(id.span.start) else {
            return;
        };
        if !expr.operator.is_assign() {
            self.state.keys.remove(&binding);
            return;
        }
        match replay_single_key(self.flow, &self.state.keys, &expr.right) {
            Some(entry) if self.flow.cursor_flow.can_track(binding) => {
                self.state.keys.insert(binding, entry);
            }
            _ => {
                self.state.keys.remove(&binding);
            }
        }
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        walk::walk_unary_expression(self, expr);
        if expr.operator.is_delete() {
            if let Some(member) = unwrap_ast(&expr.argument).as_member_expression() {
                self.clear_member(member.object());
            }
        }
    }

    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        walk::walk_update_expression(self, expr);
        if let oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = &expr.argument
        {
            if let Some(binding) = self.flow.timers.binding_at(id.span.start) {
                self.state.keys.remove(&binding);
            }
        }
    }

    fn visit_if_statement(&mut self, stmt: &IfStatement<'a>) {
        self.replay_if(stmt);
    }
    fn visit_logical_expression(&mut self, expr: &LogicalExpression<'a>) {
        self.replay_logical(expr);
    }
    fn visit_conditional_expression(&mut self, expr: &ConditionalExpression<'a>) {
        self.replay_conditional(expr);
    }
    fn visit_switch_statement(&mut self, stmt: &SwitchStatement<'a>) {
        self.replay_switch(stmt);
    }
    fn visit_for_statement(&mut self, stmt: &ForStatement<'a>) {
        if let Some(init) = &stmt.init {
            self.visit_for_statement_init(init);
        }
        self.run_inner_loop(
            &stmt.body,
            stmt.test.as_ref(),
            stmt.update.as_ref(),
            stmt.test.is_some(),
        );
    }
    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        self.visit_expression(&stmt.right);
        self.clear_for_left(&stmt.left);
        self.run_inner_loop(&stmt.body, None, None, true);
    }
    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        self.visit_expression(&stmt.right);
        self.clear_for_left(&stmt.left);
        self.run_inner_loop(&stmt.body, None, None, true);
    }
    fn visit_while_statement(&mut self, stmt: &WhileStatement<'a>) {
        self.run_inner_loop(&stmt.body, Some(&stmt.test), None, true);
    }
    fn visit_do_while_statement(&mut self, stmt: &DoWhileStatement<'a>) {
        self.run_inner_loop(&stmt.body, Some(&stmt.test), None, false);
    }
    fn visit_try_statement(&mut self, stmt: &TryStatement<'a>) {
        self.replay_try(stmt);
    }

    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'a>) {
        if let Some(arg) = &stmt.argument {
            self.visit_expression(arg);
        }
        self.record_drop_if_unsatisfied();
        self.state.live = false;
    }

    fn visit_throw_statement(&mut self, stmt: &ThrowStatement<'a>) {
        self.visit_expression(&stmt.argument);
        if let Some(frame) = self.thrown.last_mut() {
            frame.push(self.state.clone());
        }
        self.state.live = false;
    }

    fn visit_break_statement(&mut self, stmt: &BreakStatement<'a>) {
        if stmt.label.is_none() && (self.inner_loop_depth > 0 || self.inner_switch_depth > 0) {
            if let Some(frame) = self.inner_breaks.last_mut() {
                frame.push(self.state.clone());
            }
        } else {
            self.record_drop_if_unsatisfied();
        }
        self.state.live = false;
    }

    fn visit_continue_statement(&mut self, stmt: &ContinueStatement<'a>) {
        if stmt.label.is_some() || self.inner_loop_depth == 0 {
            self.record_drop_if_unsatisfied();
        }
        self.state.live = false;
    }
}
