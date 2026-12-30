use super::replay::{BackEdgeReplay, ReplayState};
use super::replay_writes::collect_written_bindings;
use oxc_ast::ast::{
    ConditionalExpression, IfStatement, LogicalExpression, SwitchStatement, TryStatement,
};
use oxc_ast_visit::Visit;
use oxc_syntax::operator::LogicalOperator;

impl BackEdgeReplay<'_> {
    pub(super) fn replay_if(&mut self, stmt: &IfStatement<'_>) {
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
        self.visit_expression(&expr.test);
        let (truthy, falsy) = self.split_test(&expr.test);
        self.state = truthy;
        self.visit_expression(&expr.consequent);
        let after_then = std::mem::replace(&mut self.state, falsy);
        self.visit_expression(&expr.alternate);
        self.state.join_with(after_then, &self.tracked);
    }

    pub(super) fn replay_switch(&mut self, stmt: &SwitchStatement<'_>) {
        self.visit_expression(&stmt.discriminant);
        let mut test_state = self.state.clone();
        let has_default = stmt.cases.iter().any(|c| c.test.is_none());
        let mut matched = Vec::with_capacity(stmt.cases.len());
        for case in &stmt.cases {
            if let Some(test) = &case.test {
                self.state = test_state;
                self.visit_expression(test);
                test_state = self.state.clone();
                matched.push(Some(test_state.clone()));
            } else {
                matched.push(None);
            }
        }
        let mut out = if has_default {
            ReplayState::default()
        } else {
            test_state.clone()
        };
        let break_idx = self.inner_breaks.len();
        self.inner_breaks.push(Vec::new());
        self.unlabeled_breaks.push(break_idx);
        let label_count = self.bind_pending_labels(break_idx, None);
        let mut fallthrough = ReplayState::default();
        for (case, case_match) in stmt.cases.iter().zip(matched) {
            let mut case_in = case_match.unwrap_or_else(|| test_state.clone());
            case_in.join_with(fallthrough, &self.tracked);
            self.state = case_in;
            for s in &case.consequent {
                self.visit_statement(s);
            }
            fallthrough = self.state.clone();
        }
        out.join_with(fallthrough, &self.tracked);
        self.inner_labels
            .truncate(self.inner_labels.len() - label_count);
        self.unlabeled_breaks.pop();
        for brk in self.inner_breaks.pop().unwrap_or_default() {
            out.join_with(brk, &self.tracked);
        }
        self.state = out;
    }

    pub(super) fn replay_try(&mut self, stmt: &TryStatement<'_>) {
        let before = self.state.clone();
        let written = collect_written_bindings(self.flow, &stmt.block);
        if stmt.handler.is_some() {
            self.thrown.push(Vec::new());
        }
        self.visit_block_statement(&stmt.block);
        let after_try = self.state.clone();
        if let Some(handler) = &stmt.handler {
            let mut catch_in = before;
            catch_in
                .keys
                .retain(|slot, _| !written.contains(&slot.binding()));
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
            self.state.live &= saved_live;
        }
    }
}
