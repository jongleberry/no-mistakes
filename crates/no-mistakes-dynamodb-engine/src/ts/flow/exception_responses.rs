use super::expressions::State;
use crate::flow_index::cursor_loop::KeySlot;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{ArrowFunctionExpression, CatchClause, Function, Statement, TryStatement};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

use rustc_hash::FxHashMap;

pub(crate) struct CursorCatch {
    function_base: usize,
    scope_depth: usize,
    before_keys: FxHashMap<KeySlot, Vec<usize>>,
    before_live: bool,
    thrown: Vec<State>,
}

impl FlowIndex {
    pub(in crate::ts) fn begin_cursor_catch(&mut self) {
        self.cursor_catches.push(CursorCatch {
            function_base: self.function_base,
            scope_depth: self.scopes.len(),
            before_keys: self.cursor_flow.keys.clone(),
            before_live: self.cursor_flow.live,
            thrown: Vec::new(),
        });
    }

    pub(super) fn capture_cursor_throw(&mut self) {
        let Some(frame) = self.cursor_catches.last() else {
            return;
        };
        if frame.function_base != self.function_base {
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
        let written = super::loop_keys::collect_written_bindings(self, &stmt.block);
        let mut catch_keys = frame.before_keys;
        catch_keys.retain(|slot, _| !written.contains(&slot.binding()));
        if frame.thrown.is_empty() {
            let after_muts = self.mutations.clone();
            let after_keys = std::mem::replace(&mut self.cursor_flow.keys, catch_keys);
            let after_live = self.cursor_flow.live;
            self.cursor_flow.live = frame.before_live;
            self.visit_catch_clause(handler);
            self.cursor_flow.live = crate::flow_index::cursor_loop::join_live_cursor(
                &mut self.mutations,
                &mut self.cursor_flow.keys,
                self.cursor_flow.live,
                after_muts,
                after_keys,
                after_live,
            );
            return;
        }

        // The existing normal approximation covers implicit exceptions.
        // Explicit throws contribute only to catch entry, never case fallthrough.
        let normal = self.expression_state();
        let mut base = normal.clone();
        base.keys = catch_keys;
        base.live = frame.before_live;
        let mut entry = Some(base);
        for thrown in frame.thrown {
            entry = self.join_expression_states(entry, Some(thrown));
        }
        self.install_expression_state(entry.expect("cursor catch entry"));
        self.visit_catch_clause(handler);
        // A return or break from finally can override an abrupt catch exit.
        // Cleanup alone does not make that exit reach the next statement.
        let finalizer_overrides = stmt.finalizer.as_ref().is_some_and(|block| {
            let mut finder = FinalizerExit {
                found: false,
                can_break: self.in_cursor_switch(),
            };
            finder.visit_block_statement(block);
            finder.found
        });
        let caught = (finalizer_overrides
            || !handler
                .body
                .body
                .last()
                .is_some_and(|statement| self.leaves_cursor_case(statement)))
        .then(|| {
            let mut state = self.expression_state();
            if finalizer_overrides {
                state.live = true;
            }
            state
        });
        let protected_completes = finalizer_overrides
            || !stmt
                .block
                .body
                .last()
                .is_some_and(|statement| self.ends_normal_completion(statement));
        let protected = protected_completes.then(|| {
            let mut state = normal.clone();
            if finalizer_overrides {
                state.live = true;
            }
            state
        });
        let outgoing = self.join_expression_states(protected, caught);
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

struct FinalizerExit {
    found: bool,
    can_break: bool,
}

impl<'a> Visit<'a> for FinalizerExit {
    fn visit_statement(&mut self, stmt: &Statement<'a>) {
        match stmt {
            Statement::ReturnStatement(_) => self.found = true,
            Statement::BreakStatement(stmt) => {
                self.found |= self.can_break && stmt.label.is_none();
            }
            Statement::SwitchStatement(_)
            | Statement::ForStatement(_)
            | Statement::ForInStatement(_)
            | Statement::ForOfStatement(_)
            | Statement::WhileStatement(_)
            | Statement::DoWhileStatement(_) => {
                let outer = std::mem::replace(&mut self.can_break, false);
                walk::walk_statement(self, stmt);
                self.can_break = outer;
            }
            _ => walk::walk_statement(self, stmt),
        }
    }

    fn visit_function(&mut self, _function: &Function<'a>, _flags: ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _arrow: &ArrowFunctionExpression<'a>) {}
}
