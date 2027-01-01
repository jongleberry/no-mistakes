//! `Visit` implementation for `HandlerWalker`.

use super::super::expr::{symbol_of, unwrap_expr};
use super::super::module::target_for_expr;
use super::{is_read_only_call, HandlerWalker};
use oxc_ast::ast::{Expression, Statement};
use oxc_ast_visit::Visit;

impl<'a> Visit<'a> for HandlerWalker<'_> {
    fn visit_statement(&mut self, stmt: &Statement<'a>) {
        match stmt {
            Statement::TryStatement(t) => {
                self.visit_block_statement(&t.block);
                if let Some(f) = &t.finalizer {
                    self.visit_block_statement(f);
                }
            }
            Statement::ExpressionStatement(e) => self.visit_expression(&e.expression),
            Statement::BlockStatement(b) => self.visit_block_statement(b),
            Statement::VariableDeclaration(v) => {
                for decl in &v.declarations {
                    if let Some(init) = &decl.init {
                        self.visit_expression(init);
                    }
                }
            }
            Statement::IfStatement(if_stmt) => {
                self.current_if_line = if_stmt.span.start as usize;
                self.check_early_return_guard(&if_stmt.test, &if_stmt.consequent);
                if if_stmt.alternate.is_some() || !self.is_conditional_clear_if(&if_stmt.consequent)
                {
                    self.sets.clear();
                }
            }
            _ => self.sets.clear(),
        }
    }

    // Only direct operations on the same straight-line path can prove ordering.
    fn visit_expression(&mut self, expr: &Expression<'a>) {
        match unwrap_expr(expr) {
            Expression::AwaitExpression(a) => {
                let target = if let Expression::CallExpression(call) = unwrap_expr(&a.argument) {
                    if is_read_only_call(call, self.scoping) {
                        return;
                    }
                    target_for_expr(&call.callee, self.file_facts, self.scoping)
                } else {
                    None
                };
                self.awaited_helpers.push((target, self.wrapped_transition));
            }
            Expression::CallExpression(call) => {
                if let Some(sym) = symbol_of(&call.callee, self.scoping) {
                    if let Some(&state_id) = self.scope.setter_syms.get(&sym) {
                        self.record_setter_call(state_id, call);
                        return;
                    }
                    if let Some(&tid) = self.scope.transition_start_syms.get(&sym) {
                        self.visit_transition(call, tid);
                        return;
                    }
                }
                self.record_setter_escapes(call);
            }
            _ => {}
        }
    }
}

impl HandlerWalker<'_> {
    // Only a callback passed to this bound starter runs under its pending flag.
    fn visit_transition(&mut self, call: &oxc_ast::ast::CallExpression<'_>, tid: usize) {
        let Some(callback) = call.arguments.first().and_then(|arg| arg.as_expression()) else {
            return;
        };
        let previous = self.wrapped_transition.replace(tid);
        match unwrap_expr(callback) {
            Expression::ArrowFunctionExpression(arrow) => {
                self.visit_arrow_function_body(&arrow.body);
            }
            Expression::FunctionExpression(f) => {
                if let Some(body) = &f.body {
                    self.visit_function_body(body);
                }
            }
            _ => {}
        }
        self.wrapped_transition = previous;
    }
}
