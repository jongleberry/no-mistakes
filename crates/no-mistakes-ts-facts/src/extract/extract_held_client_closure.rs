use super::extract_held_client::HeldClosureGuard;
use super::extract_held_client_closure_scan::collect_release_names;
use super::extract_held_client_flow::may_throw;
use super::extract_held_client_flow_control::loop_body;
use super::extract_held_client_flow_exits::Exit;
use super::extract_held_client_release::release_statement;
use crate::extract::CallableId;
use oxc_ast::ast::{CallExpression, Statement};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;

/// For each name a helper releases, records the calls proven to follow the release.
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
            last_release: state.last_release,
            after_release: state.calls,
            released_regions: state.regions,
        });
    }
}

#[derive(Clone, Default)]
pub(super) struct PathState {
    pub(super) released: bool,
    pub(super) calls: Vec<u32>,
    regions: Vec<(u32, u32)>,
    pending: Vec<Exit>,
    last_release: u32,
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
        let span = stmt.span();
        state.regions.push((span.start, span.end));
        CallFinder(&mut state.calls).visit_statement(stmt);
        return true;
    }
    // A rejected operand can reach finally without completing the release.
    let release = release_statement(stmt);
    if release.map_or_else(|| may_throw(stmt), |(_, throws)| throws) {
        state.pending.push(Exit::Throw);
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
            let mut body = state.branch();
            walk_statements(&try_stmt.block.body, name, &mut body);
            if let Some(handler) = &try_stmt.handler {
                body.pending.retain(|exit| *exit != Exit::Throw);
                let mut catch_state = state.branch();
                walk_statements(&handler.body.body, name, &mut catch_state);
                body.merge(catch_state);
            }
            if let Some(finalizer) = &try_stmt.finalizer {
                // Every abrupt exit runs finally, including paths that bypassed release.
                let normal_released = body.released;
                body.released &= body.pending.is_empty();
                let pending = std::mem::take(&mut body.pending);
                walk_statements(&finalizer.body, name, &mut body);
                if !body.released {
                    body.pending.extend(pending);
                }
                body.released |= normal_released;
            }
            state.released = body.released;
            state.absorb(body);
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
                arm.pending.retain(|exit| *exit != Exit::Break(None));
                state.absorb(arm);
            }
        }
        Statement::ExpressionStatement(_) if release.is_some_and(|(target, _)| target == name) => {
            state.last_release = stmt.span().start;
            state.released = true;
        }
        Statement::ReturnStatement(_)
        | Statement::ThrowStatement(_)
        | Statement::BreakStatement(_)
        | Statement::ContinueStatement(_) => {
            state.pending.push(Exit::from_statement(stmt));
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
    if let Statement::DoWhileStatement(loop_stmt) = stmt {
        state.released = body_state.released
            && !body_state
                .pending
                .iter()
                .any(|exit| matches!(exit, Exit::Break(_) | Exit::Continue(_)));
        if state.released {
            CallFinder(&mut state.calls).visit_expression(&loop_stmt.test);
        }
    }
    body_state
        .pending
        .retain(|exit| !matches!(exit, Exit::Break(None) | Exit::Continue(None)));
    state.absorb(body_state);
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
        self.released &= other.released;
        self.absorb(other);
    }

    fn absorb(&mut self, other: Self) {
        self.calls.extend(other.calls);
        self.regions.extend(other.regions);
        self.pending.extend(other.pending);
        self.last_release = self.last_release.max(other.last_release);
    }
}

struct CallFinder<'a>(&'a mut Vec<u32>);

impl<'a> Visit<'a> for CallFinder<'_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.0.push(call.span.start);
        walk::walk_call_expression(self, call);
    }
}
