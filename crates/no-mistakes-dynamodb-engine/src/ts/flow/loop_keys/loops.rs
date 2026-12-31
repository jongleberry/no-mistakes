use super::super::super::literals::unwrap_ast;
use super::cursor_edges::join_opt_exit;
use crate::flow_index::cursor_loop::CursorExit;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{Expression, Statement};
use oxc_ast_visit::Visit;
use oxc_span::Span;
use oxc_syntax::operator::LogicalOperator;

impl FlowIndex {
    pub(in crate::ts) fn eval_cursor_test(
        &self,
        test: &Expression<'_>,
        state: CursorExit,
    ) -> (Option<CursorExit>, Option<CursorExit>) {
        match unwrap_ast(test) {
            Expression::BooleanLiteral(b) if b.value => (Some(state), None),
            Expression::BooleanLiteral(_) => (None, Some(state)),
            Expression::LogicalExpression(expr) if expr.operator == LogicalOperator::And => {
                let (lt, lf) = self.eval_cursor_test(&expr.left, state);
                let (rt, rf) = lt.map_or((None, None), |s| self.eval_cursor_test(&expr.right, s));
                (rt, join_opt_exit(lf, rf))
            }
            Expression::LogicalExpression(expr) if expr.operator == LogicalOperator::Or => {
                let (lt, lf) = self.eval_cursor_test(&expr.left, state);
                let (rt, rf) = lf.map_or((None, None), |s| self.eval_cursor_test(&expr.right, s));
                (join_opt_exit(lt, rt), rf)
            }
            Expression::AssignmentExpression(assign) if assign.operator.is_assign() => {
                self.eval_cursor_test(&assign.right, state)
            }
            test => {
                if let Some((calls, present)) = self.carried_presence_tests_in(&state.keys, test) {
                    let mut truthy = state.clone();
                    let mut falsy = state;
                    let absent = if present { &mut falsy } else { &mut truthy };
                    for call in calls {
                        absent.mutations.entry(call).or_default().cursor_absent = true;
                    }
                    return (Some(truthy), Some(falsy));
                }
                (Some(state.clone()), Some(state))
            }
        }
    }

    pub(in crate::ts) fn split_loop_entry(&mut self, test: &Expression<'_>) {
        if !self.cursor_flow.live {
            return;
        }
        let state = self.snapshot_cursor();
        let (enter, skip) = self.eval_cursor_test(test, state);
        if let Some(mut skip) = skip {
            skip.is_entry_skip = true;
            if let Some(scope) = self.active() {
                scope.cursor.exits.push(skip);
            }
        }
        match enter {
            Some(enter) => {
                self.mutations = enter.mutations;
                self.cursor_flow.keys = enter.keys;
                self.cursor_flow.live = true;
            }
            None => self.cursor_flow.live = false,
        }
    }

    pub(in crate::ts) fn finish_loop_back_edge(
        &mut self,
        loop_span: Span,
        body: &Statement<'_>,
        test: Option<&Expression<'_>>,
        merged: CursorExit,
        replay_test: bool,
    ) {
        let repeat = match test {
            Some(test) => {
                let (repeat, exit) = self.eval_cursor_test(test, merged);
                if let Some(exit) = exit {
                    if let Some(scope) = self.active() {
                        scope.cursor.exits.push(exit);
                    }
                }
                repeat
            }
            None => Some(merged),
        };
        if let Some(back_edge) = repeat {
            self.check_loop_back_edge(
                loop_span,
                body,
                replay_test.then_some(test).flatten(),
                &back_edge,
            );
        }
    }

    pub(in crate::ts) fn walk_cursor_while(&mut self, stmt: &oxc_ast::ast::WhileStatement<'_>) {
        self.visit_expression(&stmt.test);
        self.split_loop_entry(&stmt.test);
        self.visit_statement(&stmt.body);
        if let Some(merged) = self.merge_loop_continues() {
            self.finish_loop_back_edge(stmt.span, &stmt.body, Some(&stmt.test), merged, true);
        }
    }

    pub(in crate::ts) fn walk_cursor_do_while(
        &mut self,
        stmt: &oxc_ast::ast::DoWhileStatement<'_>,
    ) {
        self.visit_statement(&stmt.body);
        if let Some(merged) = self.merge_loop_continues() {
            self.mutations = merged.mutations;
            self.cursor_flow.keys = merged.keys;
            self.cursor_flow.live = true;
            self.visit_expression(&stmt.test);
            let state = self.snapshot_cursor();
            self.finish_loop_back_edge(stmt.span, &stmt.body, Some(&stmt.test), state, false);
        } else {
            self.cursor_flow.live = false;
            self.visit_expression(&stmt.test);
        }
    }

    pub(in crate::ts) fn for_in_loop(&mut self, stmt: &oxc_ast::ast::ForInStatement<'_>) {
        self.push();
        let outer = self.enter_loop(stmt.span.start as usize);
        self.save_cursor_exit();
        self.visit_for_statement_left(&stmt.left);
        self.clear_carried_for_left(&stmt.left);
        self.visit_expression(&stmt.right);
        self.visit_statement(&stmt.body);
        self.finish_loop(&stmt.body, None, None, true);
        self.pop();
        self.complete_child(false, None);
        self.current = outer;
    }
}
