use super::super::{batch_return::LeftoversSource, literals::unwrap_ast};
use super::expressions::State;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{Expression, IfStatement, Statement};
use oxc_ast_visit::Visit;

fn has_expression_paths(test: &Expression<'_>) -> bool {
    matches!(
        unwrap_ast(test),
        Expression::LogicalExpression(_) | Expression::ConditionalExpression(_)
    )
}

impl FlowIndex {
    pub(super) fn visit_if_flow<'a>(&mut self, stmt: &IfStatement<'a>) {
        if self.tracks_expression_paths()
            && (has_expression_paths(&stmt.test) || self.has_joined_response())
        {
            self.visit_expression_branches(stmt);
        } else {
            self.visit_expression(&stmt.test);
            self.conditional(|flow| flow.visit_branches(stmt));
        }
    }

    fn has_joined_response(&self) -> bool {
        use crate::flow_index::Binding;
        !self.response_alternatives.is_empty()
            && self.scopes[self.function_base..].iter().any(|scope| {
                scope
                    .values()
                    .any(|binding| matches!(binding, Some(Binding::ResponseAlternatives(_))))
            })
    }

    fn visit_expression_branches<'a>(&mut self, stmt: &IfStatement<'a>) {
        let mut test = self.expression_outcomes(&stmt.test);
        let on_false = self.false_outcome(&mut test);
        let guard = self.leftovers_guard(&stmt.test);
        let mut consequent = self.expression_arm(test.truthy, stmt, guard.as_ref(), true);
        let mut alternate = self.expression_arm(on_false, stmt, guard.as_ref(), false);
        let then_returns = returns(&stmt.consequent);
        let else_returns = stmt.alternate.as_ref().is_some_and(returns);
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

    fn expression_arm<'a>(
        &mut self,
        incoming: Option<State>,
        stmt: &IfStatement<'a>,
        guard: Option<&(LeftoversSource, bool)>,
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

    fn arm<'a>(&mut self, stmt: &Statement<'a>) {
        self.push();
        self.visit_statement(stmt);
        self.pop();
    }

    pub(super) fn visit_branches<'a>(&mut self, stmt: &IfStatement<'a>) {
        // Start both arms with the same evidence, including the implicit else.
        let before = self.mutations.clone();
        let incoming = self
            .active()
            .map(|scope| (scope.copies.clone(), scope.writes.clone()));
        let paths = self.batch_entry();
        let guard = self.leftovers_guard(&stmt.test);
        self.apply_leftovers_guard(guard.as_ref(), true);
        let excluded = self.excluded_origin_for_delete(stmt);
        let previous = std::mem::replace(&mut self.excluded_cursor_origin, excluded);
        self.arm(&stmt.consequent);
        self.excluded_cursor_origin = previous;
        let consequent = self.batch_switch(paths);
        self.apply_leftovers_guard(guard.as_ref(), false);
        let first = incoming.and_then(|(copies, writes)| {
            let scope = self.active()?;
            let arm = std::mem::replace(&mut scope.copies, copies);
            let first_writes = std::mem::replace(&mut scope.writes, writes.clone());
            Some((arm, writes, first_writes))
        });
        let then_state = std::mem::replace(&mut self.mutations, before);
        let then_returns = returns(&stmt.consequent);
        if let Some(other) = &stmt.alternate {
            self.arm(other);
        }
        self.batch_join(consequent);
        if let (Some(scope), Some((left, before, middle))) = (self.active(), first) {
            scope.join_branches(stmt, left, before, middle);
        }
        if stmt.alternate.as_ref().is_some_and(returns) {
            self.mutations = then_state;
            return;
        }
        if then_returns {
            return;
        }
        self.join_mutations(then_state);
    }

    fn join_mutations(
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
