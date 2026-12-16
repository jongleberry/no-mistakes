use super::super::bounds::exits;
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
        self.arm(&stmt.consequent);
        let mut then_state = std::mem::replace(&mut self.mutations, before);
        let then_returns = exits(&stmt.consequent, false);
        if let Some(other) = &stmt.alternate {
            self.arm(other);
            if exits(other, false) {
                self.mutations = then_state;
                return;
            }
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
