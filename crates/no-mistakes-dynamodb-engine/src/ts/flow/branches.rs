use crate::flow_index::FlowIndex;
use oxc_ast::ast::{IfStatement, Statement};
use oxc_ast_visit::Visit;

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
