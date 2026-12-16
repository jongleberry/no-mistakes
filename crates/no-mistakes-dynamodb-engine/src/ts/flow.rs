mod branches;
mod response;

use crate::flow_index::FlowIndex;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, BlockStatement, CallExpression,
    ConditionalExpression, DoWhileStatement, ForInStatement, ForOfStatement, ForStatement,
    Function, IfStatement, LogicalExpression, Program, ReturnStatement, StaticMemberExpression,
    SwitchStatement, TryStatement, UnaryExpression, VariableDeclaration, VariableDeclarator,
    WhileStatement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;

pub(super) fn index(program: &Program<'_>, timers: super::delay::Timers) -> FlowIndex {
    let mut flow = FlowIndex::default();
    flow.timers = timers;
    flow.push();
    flow.visit_program(program);
    flow
}

impl<'a> Visit<'a> for FlowIndex {
    fn visit_function(&mut self, func: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        self.response_scope(&func.params, |flow| walk::walk_function(flow, func, flags));
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.response_scope(&arrow.params, |flow| {
            walk::walk_arrow_function_expression(flow, arrow)
        });
    }

    fn visit_function_body(&mut self, body: &oxc_ast::ast::FunctionBody<'a>) {
        let outer = self.current.take();
        let track_response_rhs = std::mem::take(&mut self.track_response_rhs);
        walk::walk_function_body(self, body);
        self.track_response_rhs = track_response_rhs;
        self.current = outer;
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        self.push();
        self.visit_exit_block(block);
        self.pop();
    }

    fn visit_continue_statement(&mut self, stmt: &oxc_ast::ast::ContinueStatement<'a>) {
        self.carry_pending(
            stmt.label.as_ref().map(|id| id.name.as_str()),
            stmt.span.start as usize,
        );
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
        for item in &decl.declarations {
            self.visit_variable_declarator(item);
            self.declare_response(item, decl.kind.is_var());
        }
        self.remember_properties(decl);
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

    fn visit_update_expression(&mut self, expr: &oxc_ast::ast::UpdateExpression<'a>) {
        if let Some(id) = expr.argument.get_identifier_name() {
            self.write(id);
        }
        walk::walk_update_expression(self, expr);
    }

    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        self.read_field(member);
        walk::walk_static_member_expression(self, member);
    }

    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'a>) {
        self.return_response(stmt);
        self.record_batch_return(stmt);
        walk::walk_return_statement(self, stmt);
        if let Some(paths) = self.batch_paths() {
            paths.break_to(None);
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.index_batch_call(call);
        walk::walk_call_expression(self, call);
    }

    fn visit_try_statement(&mut self, stmt: &TryStatement<'a>) {
        self.walk_batch_try(stmt);
    }

    fn visit_logical_expression(&mut self, expr: &LogicalExpression<'a>) {
        if self.track_response_rhs {
            self.visit_logical_arms(expr);
        } else {
            walk::walk_logical_expression(self, expr);
        }
    }

    fn visit_conditional_expression(&mut self, expr: &ConditionalExpression<'a>) {
        if self.track_response_rhs {
            self.visit_conditional_arms(expr);
        } else {
            walk::walk_conditional_expression(self, expr);
        }
    }

    fn visit_if_statement(&mut self, stmt: &IfStatement<'a>) {
        self.visit_expression(&stmt.test);
        self.conditional(|flow| flow.visit_branches(stmt));
    }

    fn visit_for_statement(&mut self, stmt: &ForStatement<'a>) {
        self.counted_loop(stmt);
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        self.push();
        let outer = self.enter_loop(stmt.span.start as usize);
        walk::walk_for_in_statement(self, stmt);
        self.finish_loop(&stmt.body, None, None);
        self.pop();
        self.complete_child(false, None);
        self.current = outer;
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        self.for_of_loop(stmt);
    }

    fn visit_while_statement(&mut self, stmt: &WhileStatement<'a>) {
        let outer = self.enter_loop(stmt.span.start as usize);
        walk::walk_while_statement(self, stmt);
        self.finish_loop(&stmt.body, Some(&stmt.test), None);
        self.complete_child(false, None);
        self.current = outer;
    }

    fn visit_do_while_statement(&mut self, stmt: &DoWhileStatement<'a>) {
        let outer = self.enter_loop(stmt.span.start as usize);
        walk::walk_do_while_statement(self, stmt);
        self.finish_loop(&stmt.body, Some(&stmt.test), None);
        self.complete_child(false, None);
        self.current = outer;
    }
}
