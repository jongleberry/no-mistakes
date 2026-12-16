use super::super::{control_flow::name, literals::unwrap_ast};
use crate::flow_index::Binding;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{ConditionalExpression, Expression, IfStatement, LogicalExpression, Statement};
use oxc_ast_visit::Visit;
use oxc_syntax::operator::LogicalOperator;

impl FlowIndex {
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
        self.arm(&stmt.consequent);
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

    pub(super) fn visit_replacement_value<'a>(
        &mut self,
        object: &Expression<'a>,
        fields: u8,
        value: &Expression<'a>,
    ) {
        // Only a tracked response-field replacement needs this path split.
        let previous = self.track_response_rhs;
        self.track_response_rhs |= fields != 0
            && matches!(
                name(object).and_then(|id| self.binding(&id)),
                Some(Binding::Call(_))
            );
        self.visit_expression(value);
        self.track_response_rhs = previous;
    }

    pub(super) fn visit_logical_arms<'a>(&mut self, expr: &LogicalExpression<'a>) {
        self.visit_expression(&expr.left);
        let runs_right = match unwrap_ast(&expr.left) {
            Expression::BooleanLiteral(value) => Some(match expr.operator {
                LogicalOperator::And => value.value,
                LogicalOperator::Or => !value.value,
                LogicalOperator::Coalesce => false,
            }),
            Expression::NullLiteral(_) => Some(expr.operator != LogicalOperator::And),
            _ => None,
        };
        match runs_right {
            Some(true) => self.visit_expression(&expr.right),
            Some(false) => {}
            None => {
                let skipped = self.mutations.clone();
                let skipped_batch = self.batch_entry();
                self.visit_expression(&expr.right);
                self.batch_join(skipped_batch);
                self.join_mutations(skipped);
            }
        }
    }

    pub(super) fn visit_conditional_arms<'a>(&mut self, expr: &ConditionalExpression<'a>) {
        self.visit_expression(&expr.test);
        if let Expression::BooleanLiteral(test) = unwrap_ast(&expr.test) {
            self.visit_expression(if test.value {
                &expr.consequent
            } else {
                &expr.alternate
            });
            return;
        }
        let before = self.mutations.clone();
        let incoming = self.batch_entry();
        self.visit_expression(&expr.consequent);
        let consequent = self.batch_switch(incoming);
        let then_state = std::mem::replace(&mut self.mutations, before);
        self.visit_expression(&expr.alternate);
        self.batch_join(consequent);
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
