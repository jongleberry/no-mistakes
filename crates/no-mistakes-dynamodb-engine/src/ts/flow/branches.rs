use super::super::{batch_return::LeftoversGuard, literals::unwrap_ast};
use super::expressions::State;
use crate::flow_index::{Binding, FlowIndex};
use oxc_ast::ast::{Expression, IfStatement, Statement};
use oxc_ast_visit::Visit;

fn has_expression_paths(test: &Expression<'_>) -> bool {
    matches!(
        unwrap_ast(test),
        Expression::LogicalExpression(_) | Expression::ConditionalExpression(_)
    )
}

impl FlowIndex {
    pub(super) fn tracks_expression_paths(&self) -> bool {
        self.current.is_some()
            || self.scopes[self.function_base..].iter().any(|scope| {
                scope
                    .values()
                    .any(|binding| binding.is_some_and(Binding::is_response))
            })
    }

    pub(super) fn visit_if_flow(&mut self, stmt: &IfStatement<'_>) {
        if self.in_cursor_switch()
            || (self.tracks_expression_paths()
                && (has_expression_paths(&stmt.test) || self.has_joined_response()))
        {
            self.conditional(|flow| flow.visit_expression_branches(stmt));
        } else {
            self.visit_expression(&stmt.test);
            self.conditional(|flow| flow.visit_branches(stmt));
        }
    }

    fn has_joined_response(&self) -> bool {
        !self.response_alternatives.is_empty()
            && self.scopes[self.function_base..].iter().any(|scope| {
                scope
                    .values()
                    .any(|binding| matches!(binding, Some(Binding::ResponseAlternatives(_))))
            })
    }

    fn visit_expression_branches(&mut self, stmt: &IfStatement<'_>) {
        let guard = self.leftovers_guard(&stmt.test);
        let mut test = self.expression_value(&stmt.test, false);
        let on_false = self.false_outcome(&mut test);
        let incoming = if test.truthy.is_some() && on_false.is_some() {
            self.loop_arm_entry()
        } else {
            None
        };
        let mut consequent = self.expression_arm(test.truthy, stmt, &guard, true);
        let first = self.finish_first_loop_arm(incoming);
        let mut alternate = self.expression_arm(on_false, stmt, &guard, false);
        self.join_loop_arms(stmt, first);
        let leaves_branch = |branch: &Statement<'_>| {
            returns(branch) || (self.in_cursor_switch() && self.leaves_cursor_case(branch))
        };
        let then_returns = leaves_branch(&stmt.consequent);
        let else_returns = stmt.alternate.as_ref().is_some_and(leaves_branch);
        // Keep scope depth intact even after a fully terminal statement.
        let outgoing = match (then_returns, else_returns) {
            (true, false) => alternate.take().or_else(|| consequent.take()),
            (false, true) => consequent.take().or_else(|| alternate.take()),
            _ => self.join_expression_states(consequent, alternate),
        };
        if let Some(outgoing) = outgoing {
            self.install_expression_state(outgoing);
        }
    }

    fn expression_arm(
        &mut self,
        incoming: Option<State>,
        stmt: &IfStatement<'_>,
        guard: &LeftoversGuard,
        consequent: bool,
    ) -> Option<State> {
        self.install_expression_state(incoming?);
        self.apply_leftovers_guard(guard, consequent);
        if consequent {
            let excluded = self.excluded_origin_for_delete(stmt);
            let previous = std::mem::replace(&mut self.excluded_cursor_origin, excluded);
            self.arm(&stmt.consequent);
            self.excluded_cursor_origin = previous;
        } else if let Some(other) = &stmt.alternate {
            self.arm(other);
        }
        Some(self.expression_state())
    }

    fn arm(&mut self, stmt: &Statement<'_>) {
        self.push();
        self.visit_statement(stmt);
        self.pop();
    }

    pub(super) fn visit_branches(&mut self, stmt: &IfStatement<'_>) {
        // Start both arms with the same evidence, including the implicit else.
        let before = self.mutations.clone();
        let incoming = self.loop_arm_entry();
        let paths = self.batch_entry();
        let guard = self.leftovers_guard(&stmt.test);
        self.apply_leftovers_guard(&guard, true);
        let excluded = self.excluded_origin_for_delete(stmt);
        let previous = std::mem::replace(&mut self.excluded_cursor_origin, excluded);
        self.arm(&stmt.consequent);
        self.excluded_cursor_origin = previous;
        let consequent = self.batch_switch(paths);
        let first = self.finish_first_loop_arm(incoming);
        let then_state = std::mem::replace(&mut self.mutations, before);
        self.apply_leftovers_guard(&guard, false);
        let then_returns = returns(&stmt.consequent);
        if let Some(other) = &stmt.alternate {
            self.arm(other);
        }
        self.batch_join(consequent);
        self.join_loop_arms(stmt, first);
        if stmt.alternate.as_ref().is_some_and(returns) {
            self.mutations = then_state;
            return;
        }
        if then_returns {
            return;
        }
        self.join_mutations(then_state);
    }

    pub(super) fn walk_cursor_while(&mut self, stmt: &oxc_ast::ast::WhileStatement<'_>) {
        self.visit_expression(&stmt.test);
        if !matches!(unwrap_ast(&stmt.test), Expression::BooleanLiteral(value) if value.value) {
            self.save_skipped_body(&stmt.test);
        }
        self.visit_statement(&stmt.body);
    }

    pub(super) fn save_skipped_body(&mut self, test: &Expression<'_>) {
        let mut skipped = self.mutations.clone();
        if let Some((call, present)) = self.presence_test(test) {
            let absent = if present {
                &mut skipped
            } else {
                &mut self.mutations
            };
            absent.entry(call).or_default().cursor_absent = true;
        }
        if let Some(scope) = self.active() {
            scope.cursor_exits.push(skipped);
        }
    }

    pub(in crate::ts) fn save_cursor_exit(&mut self) {
        if let Some(scope) = self.current.and_then(|key| self.loops.get_mut(&key)) {
            scope.cursor_exits.push(self.mutations.clone());
        }
    }

    pub(in crate::ts) fn join_mutations(
        &mut self,
        mut then_state: rustc_hash::FxHashMap<usize, crate::flow_index::Fields>,
    ) {
        // Absent entries represent paths with no reads or writes.
        for (key, state) in &mut self.mutations {
            state.join(then_state.remove(key).unwrap_or_default());
        }
        for (key, state) in then_state {
            self.mutations.entry(key).or_default().join(state);
        }
    }
}

// A loop break still reaches the code after that loop.
fn returns(stmt: &Statement<'_>) -> bool {
    match stmt {
        Statement::ReturnStatement(_) => true,
        Statement::BlockStatement(block) => block.body.last().is_some_and(returns),
        _ => false,
    }
}
