use super::{expressions::State, switch_responses::leaves_case};
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{CatchClause, Statement, TryStatement};
use oxc_ast_visit::Visit;

pub(crate) struct CursorCatch {
    function_base: usize,
    scope_depth: usize,
    thrown: Vec<State>,
}

impl FlowIndex {
    pub(in crate::ts) fn begin_cursor_catch(&mut self) {
        self.cursor_catches.push(CursorCatch {
            function_base: self.function_base,
            scope_depth: self.scopes.len(),
            thrown: Vec::new(),
        });
    }

    pub(super) fn capture_cursor_throw(&mut self) {
        let Some(frame) = self.cursor_catches.last() else {
            return;
        };
        if frame.function_base != self.function_base || !self.in_cursor_switch() {
            return;
        }
        let depth = frame.scope_depth;
        let mut thrown = self.expression_state();
        self.install_expression_state(thrown.clone());
        thrown.bindings.truncate(depth);
        self.cursor_catches
            .last_mut()
            .expect("cursor catch frame")
            .thrown
            .push(thrown);
    }

    pub(in crate::ts) fn visit_cursor_catch<'a>(
        &mut self,
        stmt: &TryStatement<'a>,
        handler: &CatchClause<'a>,
    ) {
        let frame = self.cursor_catches.pop().expect("cursor catch frame");
        if frame.thrown.is_empty() {
            self.visit_catch_clause(handler);
            return;
        }

        // The existing normal approximation covers implicit exceptions.
        // Explicit throws contribute only to catch entry, never case fallthrough.
        let normal = self.expression_state();
        let mut entry = Some(normal.clone());
        for thrown in frame.thrown {
            entry = self.join_expression_states(entry, Some(thrown));
        }
        self.install_expression_state(entry.expect("cursor catch entry"));
        self.visit_catch_clause(handler);
        // A finalizer also runs after an abrupt catch exit. Without a
        // finalizer, only real normal completions reach the outgoing join.
        let has_finalizer = stmt.finalizer.is_some();
        let caught = (has_finalizer || !handler.body.body.last().is_some_and(leaves_case))
            .then(|| self.expression_state());
        let protected_completes =
            has_finalizer || !stmt.block.body.last().is_some_and(returns_or_throws);
        let outgoing =
            self.join_expression_states(protected_completes.then(|| normal.clone()), caught);
        self.install_expression_state(outgoing.unwrap_or(normal));
    }
}

fn returns_or_throws(statement: &Statement<'_>) -> bool {
    match statement {
        Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
        Statement::BlockStatement(block) => block.body.last().is_some_and(returns_or_throws),
        Statement::IfStatement(branch) => {
            returns_or_throws(&branch.consequent)
                && branch.alternate.as_ref().is_some_and(returns_or_throws)
        }
        Statement::SwitchStatement(switch) => {
            switch.cases.iter().any(|case| case.test.is_none())
                && switch
                    .cases
                    .iter()
                    .all(|case| case.consequent.last().is_some_and(returns_or_throws))
        }
        _ => false,
    }
}
