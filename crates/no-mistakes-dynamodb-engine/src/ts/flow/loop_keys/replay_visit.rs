use super::super::super::literals::unwrap_ast;
use super::replay::BackEdgeReplay;
use crate::flow_index::cursor_loop::KeySlot;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, AssignmentTarget, BreakStatement,
    CallExpression, Class, ConditionalExpression, ContinueStatement, DoWhileStatement, Expression,
    ForInStatement, ForOfStatement, ForStatement, Function, IfStatement, LabeledStatement,
    LogicalExpression, ReturnStatement, Statement, SwitchStatement, ThrowStatement, TryStatement,
    UnaryExpression, UpdateExpression, VariableDeclarator, WhileStatement,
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
            let carried = self.eval_arg_keys(arg);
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
        for id in decl.id.get_binding_identifiers() {
            let binding = self.flow.timers.binding_id(id.span.start);
            self.state.keys.retain(|slot, _| slot.binding() != binding);
        }
        if let (oxc_ast::ast::BindingPattern::BindingIdentifier(id), Some(init)) =
            (&decl.id, &decl.init)
        {
            let binding = self.flow.timers.binding_id(id.span.start);
            let val = self.eval_single_key(init);
            if let Some(entry) = val {
                if self.flow.cursor_flow.can_track(binding) {
                    self.state.keys.insert(KeySlot::Var(binding), entry);
                }
            } else if let Expression::ObjectExpression(obj) = unwrap_ast(init) {
                self.seed_object_props(binding, obj);
            }
        } else if let Some(init) = &decl.init {
            self.visit_expression(init);
        }
    }

    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        if let AssignmentTarget::StaticMemberExpression(m) = &expr.left {
            if let Expression::Identifier(id) = unwrap_ast(&m.object) {
                let val = self.eval_single_key(&expr.right);
                if let Some(binding) = self.flow.timers.binding_at(id.span.start) {
                    self.remove_slot_and_aliases(&KeySlot::Var(binding));
                    let slot = KeySlot::Prop(binding, m.property.name.to_string());
                    self.state.keys.remove(&slot);
                    if expr.operator.is_assign() && self.flow.cursor_flow.can_track_prop(binding) {
                        if let Some(entry) = val {
                            self.state.keys.insert(slot, entry);
                        }
                    }
                }
                return;
            }
        }
        if let Some(member) = expr.left.as_member_expression() {
            self.visit_expression(member.object());
            self.visit_expression(&expr.right);
            self.clear_member_target(member);
            return;
        }
        let val = self.eval_single_key(&expr.right);
        let AssignmentTarget::AssignmentTargetIdentifier(id) = &expr.left else {
            self.clear_target_bindings(&expr.left);
            return;
        };
        let Some(binding) = self.flow.timers.binding_at(id.span.start) else {
            return;
        };
        self.state.keys.retain(|slot, _| slot.binding() != binding);
        if !expr.operator.is_assign() {
            return;
        }
        if let Some(entry) = val {
            if self.flow.cursor_flow.can_track(binding) {
                self.state.keys.insert(KeySlot::Var(binding), entry);
            }
        } else if let Expression::ObjectExpression(obj) = unwrap_ast(&expr.right) {
            self.seed_object_props(binding, obj);
        }
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        walk::walk_unary_expression(self, expr);
        if expr.operator.is_delete() {
            if let Some(member) = unwrap_ast(&expr.argument).as_member_expression() {
                self.clear_member_target(member);
            }
        }
    }

    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        walk::walk_update_expression(self, expr);
        if let oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = &expr.argument
        {
            if let Some(binding) = self.flow.timers.binding_at(id.span.start) {
                self.state.keys.retain(|slot, _| slot.binding() != binding);
            }
        } else if let Some(member) = expr.argument.as_member_expression() {
            self.clear_member_target(member);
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
    fn visit_labeled_statement(&mut self, stmt: &LabeledStatement<'a>) {
        self.replay_labeled(stmt);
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
        self.replay_break(stmt);
    }
    fn visit_continue_statement(&mut self, stmt: &ContinueStatement<'a>) {
        self.replay_continue(stmt);
    }
}
