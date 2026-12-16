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

    pub(super) fn visit_if_flow<'a>(&mut self, stmt: &IfStatement<'a>) {
        if self.tracks_expression_paths()
            && (has_expression_paths(&stmt.test) || self.has_joined_response())
        {
            self.conditional(|flow| flow.visit_expression_branches(stmt));
        } else {
            self.inspect_computed_cursor_test(&stmt.test);
            self.visit_expression(&stmt.test);
            self.conditional(|flow| flow.visit_branches(stmt));
        }
    }

    pub(super) fn inspect_computed_cursor_test(&mut self, test: &Expression<'_>) {
        use oxc_syntax::operator::BinaryOperator::{StrictEquality, StrictInequality};
        match unwrap_ast(test) {
            Expression::UnaryExpression(expr) if expr.operator.is_not() => {
                self.inspect_computed_cursor_test(&expr.argument);
            }
            Expression::BinaryExpression(expr)
                if matches!(expr.operator, StrictEquality | StrictInequality) =>
            {
                if self.absence_literal(&expr.right) {
                    self.inspect_computed_cursor_test(&expr.left);
                } else if self.absence_literal(&expr.left) {
                    self.inspect_computed_cursor_test(&expr.right);
                }
            }
            Expression::ComputedMemberExpression(member)
                if member
                    .static_property_name()
                    .is_some_and(|key| key == "LastEvaluatedKey") =>
            {
                self.read_field(&member.object, "LastEvaluatedKey");
            }
            _ => {}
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

    fn visit_expression_branches<'a>(&mut self, stmt: &IfStatement<'a>) {
        let previous = std::mem::replace(&mut self.branch_test, true);
        let mut test = self.expression_value(&stmt.test, false);
        self.branch_test = previous;
        let on_false = self.false_outcome(&mut test);
        let guard = self.leftovers_guard(&stmt.test);
        let incoming = if test.truthy.is_some() && on_false.is_some() {
            self.loop_arm_entry()
        } else {
            None
        };
        let mut consequent = self.expression_arm(test.truthy, stmt, guard.as_ref(), true);
        let first = self.finish_first_loop_arm(incoming);
        let mut alternate = self.expression_arm(on_false, stmt, guard.as_ref(), false);
        self.join_loop_arms(stmt, first);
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
        guard: Option<&LeftoversGuard>,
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
        let incoming = self.loop_arm_entry();
        let paths = self.batch_entry();
        let guard = self.leftovers_guard(&stmt.test);
        self.apply_leftovers_guard(guard.as_ref(), true);
        let excluded = self.excluded_origin_for_delete(stmt);
        let previous = std::mem::replace(&mut self.excluded_cursor_origin, excluded);
        self.arm(&stmt.consequent);
        self.excluded_cursor_origin = previous;
        let consequent = self.batch_switch(paths);
        self.apply_leftovers_guard(guard.as_ref(), false);
        let first = self.finish_first_loop_arm(incoming);
        let then_state = std::mem::replace(&mut self.mutations, before);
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
