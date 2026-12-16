use crate::flow_index::{Binding, FlowIndex, Loop, Request};
use oxc_ast::ast::{IfStatement, Statement};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;
use rustc_hash::FxHashMap;

type Copies = FxHashMap<Request, Binding>;
type Writes = FxHashMap<Request, usize>;

impl Loop {
    fn join_branches(
        &mut self,
        stmt: &IfStatement<'_>,
        left: Copies,
        before: Writes,
        middle: Writes,
    ) {
        let protected = self.protected_depth > 0;
        if let Some(other) = &stmt.alternate {
            self.alternatives
                .push((stmt.consequent.span(), other.span()));
        }
        if stmt
            .alternate
            .as_ref()
            .is_some_and(|arm| exits(arm, protected))
        {
            self.copies = left;
        } else if !exits(&stmt.consequent, protected) {
            let right = std::mem::take(&mut self.copies);
            let after = self.writes.clone();
            let start = stmt.consequent.span().start as usize;
            self.join_arm(&left, &right, start, &before, &after);
            self.join_arm(&right, &left, start, &before, &middle);
        }
        // Only aggregate writes after each arm has saved its own continue edges.
        for (id, count) in middle {
            let added = count - before.get(&id).copied().unwrap_or_default();
            *self.writes.entry(id).or_default() += added;
        }
    }

    fn join_arm(
        &mut self,
        arm: &Copies,
        sibling: &Copies,
        start: usize,
        before: &Writes,
        after: &Writes,
    ) {
        for (id, &value) in arm {
            if let Binding::Subset(call) = value {
                // An arm that skipped this send can preserve its subset only
                // when it also left the request untouched.
                let skipped = call >= start && before.get(id) == after.get(id);
                if !skipped && sibling.get(id) != Some(&value) {
                    self.overwritten.insert((call, id.clone()));
                    continue;
                }
            }
            self.copies.insert(id.clone(), value);
        }
    }
}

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
        let mut then_state = std::mem::replace(&mut self.mutations, before);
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

fn exits(stmt: &Statement<'_>, protected: bool) -> bool {
    match stmt {
        Statement::ThrowStatement(_) => !protected,
        Statement::BreakStatement(_)
        | Statement::ContinueStatement(_)
        | Statement::ReturnStatement(_) => true,
        Statement::BlockStatement(block) => {
            block.body.last().is_some_and(|last| exits(last, protected))
        }
        _ => false,
    }
}
