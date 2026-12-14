use super::extract_held_client::HeldClosureGuard;
use super::extract_held_client_closure_scan::{collect_release_names, CallFinder, Guard};
use super::extract_held_client_flow_control::loop_body;
use super::extract_held_client_flow_exits::Exit;
use super::extract_held_client_release::{call_before_release, release_statement};
use super::ImportCollector;
use crate::extract::CallableId;
use oxc_ast::ast::Statement;
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;

/// For each name a helper releases, records the calls proven to follow the release.
pub(super) fn record_closure_guards(
    statements: &[Statement<'_>],
    owner: CallableId,
    collector: &mut ImportCollector,
) {
    let mut names = Vec::new();
    collect_release_names(statements, &mut names);
    names.sort_unstable();
    names.dedup();
    for name in names {
        let mut state = PathState::default();
        walk_statements(
            statements,
            &Guard {
                name: &name,
                collector,
                locals: Vec::new(),
            },
            &mut state,
        );
        let guards = &mut collector.value_flow.held_client.closure_guards;
        guards.push(HeldClosureGuard {
            owner,
            immediate_call: call_before_release(statements, &name),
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

fn walk_statements(statements: &[Statement<'_>], guard: &Guard<'_>, state: &mut PathState) {
    let scoped = guard.scoped(statements);
    for stmt in statements {
        if !walk_statement(stmt, &scoped, state) {
            return;
        }
    }
}

fn walk_statement(stmt: &Statement<'_>, guard: &Guard<'_>, state: &mut PathState) -> bool {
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
    if release.map_or_else(|| guard.may_throw(stmt), |(_, throws)| throws) {
        state.pending.push(Exit::Throw);
    }
    match stmt {
        Statement::BlockStatement(block) => walk_statements(&block.body, guard, state),
        Statement::IfStatement(if_stmt) => {
            join_arms(
                state,
                |arm| {
                    let _ = walk_statement(&if_stmt.consequent, guard, arm);
                },
                |arm| {
                    if let Some(alt) = &if_stmt.alternate {
                        let _ = walk_statement(alt, guard, arm);
                    }
                },
            );
        }
        Statement::TryStatement(try_stmt) => {
            let mut body = state.branch();
            walk_statements(&try_stmt.block.body, guard, &mut body);
            if let Some(handler) = &try_stmt.handler {
                body.pending.retain(|exit| *exit != Exit::Throw);
                let mut catch_state = state.branch();
                walk_statements(&handler.body.body, guard, &mut catch_state);
                body.merge(catch_state);
            }
            if let Some(finalizer) = &try_stmt.finalizer {
                // Every abrupt exit runs finally, including paths that bypassed release.
                let normal_released = body.released;
                body.released &= body.pending.is_empty();
                let pending = std::mem::take(&mut body.pending);
                walk_statements(&finalizer.body, guard, &mut body);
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
        | Statement::ForOfStatement(_) => note_loop(stmt, guard, state),
        Statement::SwitchStatement(switch_stmt) => {
            for case in &switch_stmt.cases {
                let mut arm = state.branch();
                walk_statements(&case.consequent, guard, &mut arm);
                arm.pending.retain(|exit| *exit != Exit::Break(None));
                state.absorb(arm);
            }
        }
        Statement::ExpressionStatement(_)
            if release.is_some_and(|(target, _)| target == guard.name) =>
        {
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

fn note_loop(stmt: &Statement<'_>, guard: &Guard<'_>, state: &mut PathState) {
    let Some(body) = loop_body(stmt) else {
        return;
    };
    let mut body_state = state.branch();
    let _ = walk_statement(body, guard, &mut body_state);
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
