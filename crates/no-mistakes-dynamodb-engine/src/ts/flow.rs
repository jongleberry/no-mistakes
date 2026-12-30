mod branches;
mod exception_responses;
mod exhaustion;
mod expressions;
mod guarded_cursor;
mod guards;
mod identity_guard;
mod join;
mod joined_responses;
mod loop_keys;
mod patterns;
mod response;
mod returns;
mod switch_responses;
pub(crate) use {exception_responses::CursorCatch, switch_responses::CursorSwitch};
mod var_scope;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, BlockStatement, CallExpression,
    ConditionalExpression, DoWhileStatement, ForInStatement, ForOfStatement, ForStatement,
    Function, IfStatement, LogicalExpression, ReturnStatement, StaticMemberExpression,
    SwitchStatement, TryStatement, UnaryExpression, VariableDeclaration, WhileStatement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;
impl<'a> Visit<'a> for FlowIndex {
    fn visit_function(&mut self, func: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        self.response_scope(&func.params, |flow| walk::walk_function(flow, func, flags));
    }
    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.response_scope(&arrow.params, |flow| {
            walk::walk_arrow_function_expression(flow, arrow);
        });
    }
    fn visit_function_body(&mut self, body: &oxc_ast::ast::FunctionBody<'a>) {
        self.declare_body_vars(body);
        self.visit_guarded_statements(&body.statements);
        self.record_tails(&body.statements, &mut Vec::new());
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.push();
        self.visit_exit_block(block);
        self.pop();
    }

    fn visit_continue_statement(&mut self, stmt: &oxc_ast::ast::ContinueStatement<'a>) {
        let label = stmt.label.as_ref().map(|id| id.name.as_str());
        self.save_cursor_continue(label);
        self.carry_pending(label, stmt.span.start as usize);
        if let Some(paths) = self.batch_paths() {
            if stmt.label.is_some() {
                paths.unsupported = true;
            }
            paths.carry();
        }
    }

    fn visit_break_statement(&mut self, stmt: &oxc_ast::ast::BreakStatement<'a>) {
        if stmt.label.is_none() && self.switch_loop == self.current {
            self.record_switch_break();
            return;
        }
        self.save_cursor_break(stmt.label.as_ref().map(|id| id.name.as_str()));
        self.record_discarded_leftovers();
        if let Some(paths) = self.batch_paths() {
            paths.unsupported |= stmt.label.is_some();
            paths.break_to(None);
        }
    }

    fn visit_expression_statement(&mut self, stmt: &oxc_ast::ast::ExpressionStatement<'a>) {
        if self.timers.awaited(&stmt.expression) {
            if let Some(paths) = self.batch_paths() {
                paths.delay();
            }
        }
        walk::walk_expression_statement(self, stmt);
    }

    fn visit_labeled_statement(&mut self, stmt: &oxc_ast::ast::LabeledStatement<'a>) {
        self.labels
            .push((stmt.label.name.to_string(), stmt.body.span().start as usize));
        walk::walk_labeled_statement(self, stmt);
        self.labels.pop();
    }

    fn visit_switch_statement(&mut self, stmt: &SwitchStatement<'a>) {
        let outer = self.switch_loop;
        self.switch_loop = self.current;
        self.conditional(|flow| flow.walk_batch_switch(stmt));
        self.switch_loop = outer;
    }

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        self.visit_response_declarations(decl);
    }
    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        if !self.replace_field(expr) {
            walk::walk_assignment_expression(self, expr);
        }
        self.assign_response(expr);
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        if !expr.operator.is_delete() || !self.delete_field(&expr.argument) {
            walk::walk_unary_expression(self, expr);
        }
    }

    fn visit_throw_statement(&mut self, stmt: &oxc_ast::ast::ThrowStatement<'a>) {
        walk::walk_throw_statement(self, stmt);
        self.capture_cursor_throw();
        self.cursor_flow.live = false;
    }

    fn visit_update_expression(&mut self, expr: &oxc_ast::ast::UpdateExpression<'a>) {
        if let oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = &expr.argument
        {
            self.clear_carried_at(id.span.start);
            self.write(id.name.as_str());
        } else if let Some(member) = expr.argument.as_member_expression() {
            self.clear_carried_member(member.object());
        }
        walk::walk_update_expression(self, expr);
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        self.read_field(&member.object, member.property.name.as_str());
        walk::walk_static_member_expression(self, member);
    }

    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'a>) {
        self.visit_flow_return(stmt);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.index_cursor_arguments(call);
        self.index_batch_call(call);
        walk::walk_call_expression(self, call);
    }

    fn visit_try_statement(&mut self, stmt: &TryStatement<'a>) {
        self.conditional_depth += 1;
        self.walk_batch_try(stmt);
        self.conditional_depth -= 1;
    }

    fn visit_logical_expression(&mut self, expr: &LogicalExpression<'a>) {
        if self.tracks_expression_paths() {
            let outcome = self.logical_outcomes(expr, false);
            self.finish_expression(outcome);
        } else {
            walk::walk_logical_expression(self, expr);
        }
    }

    fn visit_conditional_expression(&mut self, expr: &ConditionalExpression<'a>) {
        if self.tracks_expression_paths() {
            let outcome = self.conditional_outcomes(expr, false);
            self.finish_expression(outcome);
        } else {
            walk::walk_conditional_expression(self, expr);
        }
    }

    fn visit_if_statement(&mut self, stmt: &IfStatement<'a>) {
        self.visit_if_flow(stmt);
    }

    fn visit_for_statement(&mut self, stmt: &ForStatement<'a>) {
        self.counted_loop(stmt);
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        self.for_in_loop(stmt);
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        self.for_of_loop(stmt);
    }

    fn visit_while_statement(&mut self, stmt: &WhileStatement<'a>) {
        let outer = self.enter_loop(stmt.span.start as usize);
        self.walk_cursor_while(stmt);
        self.finish_loop(&stmt.body, Some(&stmt.test), None, false);
        self.complete_child(false, None);
        self.current = outer;
    }

    fn visit_do_while_statement(&mut self, stmt: &DoWhileStatement<'a>) {
        let outer = self.enter_loop(stmt.span.start as usize);
        self.walk_cursor_do_while(stmt);
        self.finish_loop(&stmt.body, Some(&stmt.test), None, false);
        self.complete_child(false, None);
        self.current = outer;
    }
}
