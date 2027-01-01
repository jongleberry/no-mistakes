use super::replay::BackEdgeReplay;
use super::replay_writes::collect_target_bindings;
use oxc_ast::ast::{
    AssignmentTarget, BreakStatement, ContinueStatement, Expression, ForStatementLeft,
    LabeledStatement, Statement,
};
use oxc_ast_visit::Visit;
use rustc_hash::FxHashSet;

impl BackEdgeReplay<'_> {
    pub(super) fn bind_pending_labels(
        &mut self,
        break_idx: usize,
        cont_idx: Option<usize>,
    ) -> usize {
        let count = self.pending_labels.len();
        for name in self.pending_labels.drain(..) {
            self.inner_labels.push((name, break_idx, cont_idx));
        }
        count
    }

    pub(super) fn clear_target_bindings(&mut self, target: &AssignmentTarget<'_>) {
        let mut written = FxHashSet::default();
        collect_target_bindings(self.flow, target, &mut written);
        self.state
            .keys
            .retain(|slot, _| !written.contains(&slot.binding()));
    }

    pub(super) fn clear_for_left(&mut self, left: &ForStatementLeft<'_>) {
        if let ForStatementLeft::VariableDeclaration(decl) = left {
            for id in decl
                .declarations
                .iter()
                .flat_map(|d| d.id.get_binding_identifiers())
            {
                let binding = self.flow.timers.binding_id(id.span.start);
                self.state.keys.retain(|slot, _| slot.binding() != binding);
            }
        } else if let Some(target) = left.as_assignment_target() {
            self.clear_target_bindings(target);
        }
    }

    pub(super) fn run_inner_loop(
        &mut self,
        body: &Statement<'_>,
        test: Option<&Expression<'_>>,
        update: Option<&Expression<'_>>,
        zero_trip: bool,
    ) {
        let mut skipped = None;
        if zero_trip {
            if let Some(test) = test {
                self.visit_expression(test);
                let (enter, skip) = self.split_test(test);
                skipped = Some(skip);
                self.state = enter;
            } else {
                skipped = Some(self.state.clone());
            }
        }
        let break_idx = self.inner_breaks.len();
        let cont_idx = self.inner_continues.len();
        self.inner_breaks.push(Vec::new());
        self.inner_continues.push(Vec::new());
        self.unlabeled_breaks.push(break_idx);
        let label_count = self.bind_pending_labels(break_idx, Some(cont_idx));
        self.visit_statement(body);
        for cont in self.inner_continues.pop().unwrap_or_default() {
            self.state.join_with(cont, &self.tracked);
        }
        if self.state.live {
            if zero_trip {
                if let Some(update) = update {
                    self.visit_expression(update);
                }
            } else if let Some(test) = test {
                self.visit_expression(test);
                self.state = self.split_test(test).1;
            }
        }
        self.inner_labels
            .truncate(self.inner_labels.len() - label_count);
        self.unlabeled_breaks.pop();
        let breaks = self.inner_breaks.pop().unwrap_or_default();
        if let Some(skip) = skipped {
            self.state.join_with(skip, &self.tracked);
        }
        for brk in breaks {
            self.state.join_with(brk, &self.tracked);
        }
    }

    pub(super) fn replay_labeled(&mut self, stmt: &LabeledStatement<'_>) {
        let is_target = matches!(
            &stmt.body,
            Statement::ForStatement(_)
                | Statement::ForInStatement(_)
                | Statement::ForOfStatement(_)
                | Statement::WhileStatement(_)
                | Statement::DoWhileStatement(_)
                | Statement::SwitchStatement(_)
                | Statement::LabeledStatement(_)
        );
        if is_target {
            let saved = self.pending_labels.len();
            self.pending_labels.push(stmt.label.name.to_string());
            self.visit_statement(&stmt.body);
            self.pending_labels.truncate(saved);
        } else {
            let break_idx = self.inner_breaks.len();
            self.inner_breaks.push(Vec::new());
            let mut label_count = self.bind_pending_labels(break_idx, None);
            self.inner_labels
                .push((stmt.label.name.to_string(), break_idx, None));
            label_count += 1;
            self.visit_statement(&stmt.body);
            self.inner_labels
                .truncate(self.inner_labels.len() - label_count);
            for brk in self.inner_breaks.pop().unwrap_or_default() {
                self.state.join_with(brk, &self.tracked);
            }
        }
    }

    pub(super) fn replay_break(&mut self, stmt: &BreakStatement<'_>) {
        let target = match &stmt.label {
            Some(label) => self
                .inner_labels
                .iter()
                .rev()
                .find(|(name, _, _)| name == label.name.as_str())
                .map(|(_, idx, _)| *idx),
            None => self.unlabeled_breaks.last().copied(),
        };
        if let Some(idx) = target {
            self.inner_breaks[idx].push(self.state.clone());
        } else {
            self.record_drop_if_unsatisfied();
        }
        self.state.live = false;
    }

    pub(super) fn replay_continue(&mut self, stmt: &ContinueStatement<'_>) {
        let target = match &stmt.label {
            Some(label) => self
                .inner_labels
                .iter()
                .rev()
                .find(|(name, _, _)| name == label.name.as_str())
                .and_then(|(_, _, cont)| *cont),
            None => self.inner_continues.len().checked_sub(1),
        };
        if let Some(idx) = target {
            self.inner_continues[idx].push(self.state.clone());
        } else {
            self.record_drop_if_unsatisfied();
        }
        self.state.live = false;
    }
}
