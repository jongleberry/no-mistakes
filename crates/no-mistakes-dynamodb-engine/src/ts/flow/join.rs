use crate::flow_index::{Binding, FlowIndex, Loop, Request};
use oxc_ast::ast::{IfStatement, Statement};
use oxc_span::GetSpan;
use rustc_hash::FxHashMap;

type Copies = FxHashMap<Request, Binding>;
type Writes = FxHashMap<Request, usize>;

impl Loop {
    pub(super) fn join_branches(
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
            if let Binding::Subset(call, _) = value {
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

impl FlowIndex {
    pub(super) fn loop_arm_entry(&mut self) -> Option<(Copies, Writes)> {
        self.active()
            .map(|scope| (scope.copies.clone(), scope.writes.clone()))
    }

    pub(super) fn finish_first_loop_arm(
        &mut self,
        incoming: Option<(Copies, Writes)>,
    ) -> Option<(Copies, Writes, Writes)> {
        let (copies, writes) = incoming?;
        let scope = self.active()?;
        let arm = std::mem::replace(&mut scope.copies, copies);
        let first_writes = std::mem::replace(&mut scope.writes, writes.clone());
        Some((arm, writes, first_writes))
    }

    pub(super) fn join_loop_arms(
        &mut self,
        stmt: &IfStatement<'_>,
        first: Option<(Copies, Writes, Writes)>,
    ) {
        if let (Some(scope), Some((left, before, middle))) = (self.active(), first) {
            scope.join_branches(stmt, left, before, middle);
        }
    }
}
