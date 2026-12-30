use super::replay::{BackEdgeReplay, ReplayState};
use super::replay_writes::collect_written_bindings;
use oxc_ast::ast::{
    ConditionalExpression, IfStatement, LogicalExpression, SwitchStatement, TryStatement,
};
use oxc_ast_visit::Visit;
use oxc_syntax::operator::LogicalOperator;

impl BackEdgeReplay<'_> {
    pub(super) fn replay_if(&mut self, stmt: &IfStatement<'_>) {
        if !self.state.live {
            return;
        }
        self.visit_expression(&stmt.test);
        let (truthy, falsy) = self.split_test(&stmt.test);
        self.state = truthy;
        self.visit_statement(&stmt.consequent);
        let after_then = std::mem::replace(&mut self.state, falsy);
        if let Some(alt) = &stmt.alternate {
            self.visit_statement(alt);
        }
        self.state.join_with(after_then, &self.tracked);
    }

    pub(super) fn replay_logical(&mut self, expr: &LogicalExpression<'_>) {
        if !self.state.live {
            return;
        }
        self.visit_expression(&expr.left);
        let (truthy, falsy) = self.split_test(&expr.left);
        let (run, skip) = match expr.operator {
            LogicalOperator::And => (truthy, falsy),
            LogicalOperator::Or | LogicalOperator::Coalesce => (falsy, truthy),
        };
        self.state = run;
        self.visit_expression(&expr.right);
        self.state.join_with(skip, &self.tracked);
    }

    pub(super) fn replay_conditional(&mut self, expr: &ConditionalExpression<'_>) {
        if !self.state.live {
            return;
        }
        self.visit_expression(&expr.test);
        let (truthy, falsy) = self.split_test(&expr.test);
        self.state = truthy;
        self.visit_expression(&expr.consequent);
        let after_then = std::mem::replace(&mut self.state, falsy);
        self.visit_expression(&expr.alternate);
        self.state.join_with(after_then, &self.tracked);
    }

    pub(super) fn replay_switch(&mut self, stmt: &SwitchStatement<'_>) {
        if !self.state.live {
            return;
        }
        self.visit_expression(&stmt.discriminant);
        let entry = self.state.clone();
        let has_default = stmt.cases.iter().any(|c| c.test.is_none());
        let mut out = if has_default {
            ReplayState::default()
        } else {
            entry.clone()
        };
        self.inner_switch_depth += 1;
        self.inner_breaks.push(Vec::new());
        let mut fallthrough = ReplayState::default();
        for case in &stmt.cases {
            if let Some(test) = &case.test {
                self.state = entry.clone();
                self.visit_expression(test);
            }
            let mut case_in = entry.clone();
            case_in.join_with(fallthrough, &self.tracked);
            self.state = case_in;
            for s in &case.consequent {
                if self.state.live {
                    self.visit_statement(s);
                }
            }
            fallthrough = self.state.clone();
        }
        out.join_with(fallthrough, &self.tracked);
        self.inner_switch_depth -= 1;
        for brk in self.inner_breaks.pop().unwrap_or_default() {
            out.join_with(brk, &self.tracked);
        }
        self.state = out;
    }

    pub(super) fn replay_try(&mut self, stmt: &TryStatement<'_>) {
        if !self.state.live {
            return;
        }
        let before = self.state.clone();
        let written = collect_written_bindings(self.flow, &stmt.block);
        if stmt.handler.is_some() {
            self.thrown.push(Vec::new());
        }
        self.visit_block_statement(&stmt.block);
        let after_try = self.state.clone();
        if let Some(handler) = &stmt.handler {
            let mut catch_in = before;
            for b in written {
                catch_in.keys.remove(&b);
            }
            for t in self.thrown.pop().unwrap_or_default() {
                catch_in.join_with(t, &self.tracked);
            }
            self.state = catch_in;
            self.visit_catch_clause(handler);
            self.state.join_with(after_try, &self.tracked);
        }
        if let Some(finalizer) = &stmt.finalizer {
            let saved_live = self.state.live;
            self.state.live = true;
            self.visit_block_statement(finalizer);
            if self.state.live {
                self.state.live = saved_live;
            }
        }
    }
}
