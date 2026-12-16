use crate::flow_index::{Binding, FlowIndex};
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
        let incoming = self.active().map(|scope| scope.copies.clone());
        self.arm(&stmt.consequent);
        let then_copies = incoming.and_then(|copies| {
            self.active()
                .map(|scope| std::mem::replace(&mut scope.copies, copies))
        });
        let mut then_state = std::mem::replace(&mut self.mutations, before);
        let then_returns = returns(&stmt.consequent);
        if let Some(other) = &stmt.alternate {
            self.arm(other);
            if returns(other) {
                if let (Some(scope), Some(copies)) = (self.active(), then_copies) {
                    scope.copies = copies;
                }
                self.mutations = then_state;
                return;
            }
        }
        if then_returns {
            return;
        }
        if let (Some(scope), Some(copies)) = (self.active(), then_copies) {
            // Pagination needs one advancing path. A retry subset needs both.
            scope.copies.retain(|id, value| {
                !matches!(value, Binding::Subset(_)) || copies.get(id) == Some(value)
            });
            for (id, value) in copies {
                if matches!(value, Binding::Token(_)) {
                    scope.copies.entry(id).or_insert(value);
                }
            }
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
