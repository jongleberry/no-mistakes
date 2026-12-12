use super::extract_held_client::HeldClosureGuard;
use super::extract_held_client_closure_scan::collect_release_names;
use super::extract_held_client_flow_control::loop_body;
use super::extract_held_client_release::release_statement_name;
use crate::extract::CallableId;
use oxc_ast::ast::{CallExpression, Statement};
use oxc_ast_visit::{walk, Visit};

/// A helper releases `name` before a later pool or `fetch` call on every path that does one.
pub(super) fn record_closure_guards(
    statements: &[Statement<'_>],
    owner: CallableId,
    guards: &mut Vec<HeldClosureGuard>,
) {
    let mut names = Vec::new();
    collect_release_names(statements, &mut names);
    names.sort_unstable();
    names.dedup();
    for name in names {
        let mut state = PathState::default();
        walk_statements(statements, &name, &mut state);
        guards.push(HeldClosureGuard {
            owner,
            name,
            after_release: state.calls,
        });
    }
}

#[derive(Clone, Default)]
pub(super) struct PathState {
    pub(super) released: bool,
    pub(super) calls: Vec<u32>,
    skipped_release: bool,
}

fn walk_statements(statements: &[Statement<'_>], name: &str, state: &mut PathState) {
    for stmt in statements {
        if !walk_statement(stmt, name, state) {
            return;
        }
    }
}

fn walk_statement(stmt: &Statement<'_>, name: &str, state: &mut PathState) -> bool {
    // Unvisited expressions (including defaults and release arguments) remain
    // potential effects. Exempt only calls proven to follow the release.
    if state.released {
        CallFinder(&mut state.calls).visit_statement(stmt);
        return true;
    }
    match stmt {
        Statement::BlockStatement(block) => walk_statements(&block.body, name, state),
        Statement::IfStatement(if_stmt) => {
            join_arms(
                state,
                |arm| {
                    let _ = walk_statement(&if_stmt.consequent, name, arm);
                },
                |arm| {
                    if let Some(alt) = &if_stmt.alternate {
                        let _ = walk_statement(alt, name, arm);
                    }
                },
            );
        }
        Statement::TryStatement(try_stmt) => {
            let mut body = state.clone();
            walk_statements(&try_stmt.block.body, name, &mut body);
            if let Some(handler) = &try_stmt.handler {
                let mut catch_state = state.branch();
                walk_statements(&handler.body.body, name, &mut catch_state);
                body.merge(catch_state);
            }
            if let Some(finalizer) = &try_stmt.finalizer {
                walk_statements(&finalizer.body, name, &mut body);
            }
            *state = body;
        }
        Statement::WhileStatement(_)
        | Statement::DoWhileStatement(_)
        | Statement::ForStatement(_)
        | Statement::ForInStatement(_)
        | Statement::ForOfStatement(_) => note_loop(stmt, name, state),
        Statement::SwitchStatement(switch_stmt) => {
            for case in &switch_stmt.cases {
                let mut arm = state.branch();
                walk_statements(&case.consequent, name, &mut arm);
                state.calls.extend(arm.calls);
                state.skipped_release |= arm.skipped_release;
            }
        }
        Statement::ExpressionStatement(_) if release_statement_name(stmt) == Some(name) => {
            state.released = true;
        }
        Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => return false,
        Statement::BreakStatement(_) | Statement::ContinueStatement(_) => {
            state.skipped_release |= !state.released;
            return false;
        }
        _ => {}
    }
    true
}

fn note_loop(stmt: &Statement<'_>, name: &str, state: &mut PathState) {
    let Some(body) = loop_body(stmt) else {
        return;
    };
    let mut body_state = state.branch();
    let _ = walk_statement(body, name, &mut body_state);
    state.calls.extend(body_state.calls);
    if matches!(stmt, Statement::DoWhileStatement(_)) {
        state.released = body_state.released && !body_state.skipped_release;
    }
}

fn join_arms(
    state: &mut PathState,
    then_arm: impl FnOnce(&mut PathState),
    else_arm: impl FnOnce(&mut PathState),
) {
    let mut other = state.branch();
    then_arm(state);
    else_arm(&mut other);
    state.merge(other);
}

impl PathState {
    fn branch(&self) -> Self {
        Self {
            released: self.released,
            ..Self::default()
        }
    }

    fn merge(&mut self, other: Self) {
        self.calls.extend(other.calls);
        self.skipped_release |= other.skipped_release;
        self.released &= other.released;
    }
}

struct CallFinder<'a>(&'a mut Vec<u32>);

impl<'a> Visit<'a> for CallFinder<'_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.0.push(call.span.start);
        walk::walk_call_expression(self, call);
    }
}
