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
        let incoming = self.batch_entry();
        let guard = super::super::batch_return::leftovers_guard(&stmt.test)
            .map(|(id, on_true)| (self.request(&id), on_true));
        self.apply_leftovers_guard(guard.as_ref(), true);
        self.arm(&stmt.consequent);
        let consequent = self.batch_switch(incoming);
        self.apply_leftovers_guard(guard.as_ref(), false);
        let mut then_state = std::mem::replace(&mut self.mutations, before);
        let then_returns = returns(&stmt.consequent);
        if let Some(other) = &stmt.alternate {
            self.arm(other);
        }
        self.batch_join(consequent);
        if stmt.alternate.as_ref().is_some_and(|other| returns(other)) {
            self.mutations = then_state;
            return;
        }
        if then_returns {
            return;
        }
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
