use super::{expressions::State, switch_responses::leaves_case};
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{
    ArrowFunctionExpression, CatchClause, Function, ReturnStatement, Statement, TryStatement,
};
use oxc_ast_visit::Visit;
use oxc_syntax::scope::ScopeFlags;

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
        // A return from finally can override an abrupt catch exit.
        // Cleanup alone does not make that exit reach the next statement.
        let finalizer_returns = stmt.finalizer.as_ref().is_some_and(|block| {
            let mut finder = ReturnFinder::default();
            finder.visit_block_statement(block);
            finder.0
        });
        let caught = (finalizer_returns || !handler.body.body.last().is_some_and(leaves_case))
            .then(|| self.expression_state());
        let protected_completes = finalizer_returns
            || !stmt
                .block
                .body
                .last()
                .is_some_and(|statement| self.ends_normal_completion(statement));
        let outgoing =
            self.join_expression_states(protected_completes.then(|| normal.clone()), caught);
        self.install_expression_state(outgoing.unwrap_or(normal));
    }
    fn ends_normal_completion(&self, statement: &Statement<'_>) -> bool {
        match statement {
            Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
            Statement::BlockStatement(block) => block
                .body
                .last()
                .is_some_and(|stmt| self.ends_normal_completion(stmt)),
            Statement::IfStatement(branch) => {
                self.ends_normal_completion(&branch.consequent)
                    && branch
                        .alternate
                        .as_ref()
                        .is_some_and(|arm| self.ends_normal_completion(arm))
            }
            Statement::SwitchStatement(switch) => {
                self.terminal_cursor_switches.contains(&switch.span.start)
            }
            _ => false,
        }
    }
}

#[derive(Default)]
struct ReturnFinder(bool);

impl<'a> Visit<'a> for ReturnFinder {
    fn visit_return_statement(&mut self, _stmt: &ReturnStatement<'a>) {
        self.0 = true;
    }

    fn visit_function(&mut self, _function: &Function<'a>, _flags: ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _arrow: &ArrowFunctionExpression<'a>) {}
}
