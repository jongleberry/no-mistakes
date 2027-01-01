//! `Visit` implementation for `HandlerWalker`.

use super::super::expr::{symbol_of, unwrap_expr};
use super::super::module::target_for_expr;
use super::{guards, is_read_only_call, HandlerWalker};
use oxc_ast::ast::{Expression, Statement};
use oxc_ast_visit::Visit;

impl<'a> Visit<'a> for HandlerWalker<'_> {
    fn visit_statement(&mut self, stmt: &Statement<'a>) {
        match stmt {
            Statement::TryStatement(t) => {
                self.visit_block_statement(&t.block);
                if let Some(h) = &t.handler {
                    self.visit_catch_clause(h);
                }
                if let Some(f) = &t.finalizer {
                    let prev = self.in_finally;
                    self.in_finally = true;
                    self.visit_block_statement(f);
                    self.in_finally = prev;
                }
            }
            Statement::IfStatement(if_stmt) => {
                self.current_if_line = if_stmt.span.start as usize;
                self.check_early_return_guard(&if_stmt.test, &if_stmt.consequent);
                if self.is_conditional_clear_if(&if_stmt.test, &if_stmt.consequent) {
                    if let Some(alt) = &if_stmt.alternate {
                        self.visit_statement(alt);
                    }
                    return;
                }
                if guards::is_abort_check(&if_stmt.test) {
                    self.has_abort_or_seq = true;
                }
                oxc_ast_visit::walk::walk_if_statement(self, if_stmt);
            }
            _ => oxc_ast_visit::walk::walk_statement(self, stmt),
        }
    }

    fn visit_expression(&mut self, expr: &Expression<'a>) {
        match expr {
            Expression::AwaitExpression(a) => {
                if let Expression::CallExpression(call) = unwrap_expr(&a.argument) {
                    if !is_read_only_call(call) {
                        if let Some(target) = target_for_expr(&call.callee, self.file_facts) {
                            self.awaited_helpers.push(target);
                        }
                        self.has_awaited_write = true;
                    }
                }
                oxc_ast_visit::walk::walk_await_expression(self, a);
            }
            Expression::NewExpression(n) => {
                if matches!(unwrap_expr(&n.callee), Expression::Identifier(id) if id.name == "AbortController")
                {
                    self.has_abort_or_seq = true;
                }
                oxc_ast_visit::walk::walk_new_expression(self, n);
            }
            Expression::CallExpression(call) => {
                if let Some(sym) = symbol_of(&call.callee, self.scoping) {
                    if let Some(&state_id) = self.scope.setter_syms.get(&sym) {
                        self.record_setter_call(state_id, call);
                        return;
                    }
                    if let Some(&tid) = self.scope.transition_start_syms.get(&sym) {
                        self.wrapped_transition = Some(tid);
                    }
                }
                self.record_setter_escapes(call);
                if let Expression::StaticMemberExpression(m) = unwrap_expr(&call.callee) {
                    if m.property.name == "finally" {
                        let prev = self.in_finally;
                        self.in_finally = true;
                        for arg in &call.arguments {
                            self.visit_argument(arg);
                        }
                        self.in_finally = prev;
                        self.visit_expression(&m.object);
                        return;
                    }
                }
                oxc_ast_visit::walk::walk_call_expression(self, call);
            }
            _ => oxc_ast_visit::walk::walk_expression(self, expr),
        }
    }
}
