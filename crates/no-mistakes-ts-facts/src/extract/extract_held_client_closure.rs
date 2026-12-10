use super::extract_held_client::HeldClosureGuard;
use super::extract_held_client_closure_scan::{classify_call, collect_release_names};
use super::extract_held_client_release::{assignment_statement_name, release_statement_name};
use crate::extract::CallableId;
use oxc_ast::ast::{CallExpression, Expression, Statement};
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
            releases_before_pool: !state.bad_pool,
            releases_before_external: !state.bad_external,
        });
    }
}

#[derive(Clone, Default)]
pub(super) struct PathState {
    pub(super) released: bool,
    pub(super) bad_pool: bool,
    pub(super) bad_external: bool,
}

fn walk_statements(statements: &[Statement<'_>], name: &str, state: &mut PathState) {
    for stmt in statements {
        if state.bad_pool && state.bad_external {
            return;
        }
        if !walk_statement(stmt, name, state) {
            return;
        }
    }
}

fn walk_statement(stmt: &Statement<'_>, name: &str, state: &mut PathState) -> bool {
    match stmt {
        Statement::BlockStatement(block) => walk_statements(&block.body, name, state),
        Statement::IfStatement(if_stmt) => {
            note_expr(&if_stmt.test, name, state);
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
                let mut catch_state = state.clone();
                walk_statements(&handler.body.body, name, &mut catch_state);
                body.bad_pool |= catch_state.bad_pool;
                body.bad_external |= catch_state.bad_external;
                body.released = body.released && catch_state.released;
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
                let mut arm = state.clone();
                walk_statements(&case.consequent, name, &mut arm);
                state.bad_pool |= arm.bad_pool;
                state.bad_external |= arm.bad_external;
            }
        }
        Statement::FunctionDeclaration(_) | Statement::ClassDeclaration(_) => {}
        Statement::VariableDeclaration(decl) => {
            for declarator in &decl.declarations {
                if let Some(init) = &declarator.init {
                    note_expr(init, name, state);
                }
            }
        }
        Statement::ExpressionStatement(_)
            if release_statement_name(stmt) == Some(name)
                || assignment_statement_name(stmt) == Some(name) =>
        {
            state.released = true;
        }
        Statement::ReturnStatement(ret) => {
            if let Some(arg) = &ret.argument {
                note_expr(arg, name, state);
            }
            return false;
        }
        Statement::ThrowStatement(throw_stmt) => {
            note_expr(&throw_stmt.argument, name, state);
            return false;
        }
        Statement::BreakStatement(_) | Statement::ContinueStatement(_) => return false,
        _ => note_stmt_expr(stmt, name, state),
    }
    true
}

fn note_loop(stmt: &Statement<'_>, name: &str, state: &mut PathState) {
    let Some(body) = loop_body(stmt) else {
        return;
    };
    let mut body_state = state.clone();
    let _ = walk_statement(body, name, &mut body_state);
    state.bad_pool |= body_state.bad_pool;
    state.bad_external |= body_state.bad_external;
    if matches!(stmt, Statement::DoWhileStatement(_)) {
        state.released = body_state.released;
    }
}

pub(super) fn loop_body<'a>(stmt: &'a Statement<'a>) -> Option<&'a Statement<'a>> {
    match stmt {
        Statement::WhileStatement(loop_stmt) => Some(&loop_stmt.body),
        Statement::DoWhileStatement(loop_stmt) => Some(&loop_stmt.body),
        Statement::ForStatement(loop_stmt) => Some(&loop_stmt.body),
        Statement::ForInStatement(loop_stmt) => Some(&loop_stmt.body),
        Statement::ForOfStatement(loop_stmt) => Some(&loop_stmt.body),
        _ => None,
    }
}

fn join_arms(
    state: &mut PathState,
    then_arm: impl FnOnce(&mut PathState),
    else_arm: impl FnOnce(&mut PathState),
) {
    let mut then_state = state.clone();
    let mut else_state = state.clone();
    then_arm(&mut then_state);
    else_arm(&mut else_state);
    state.bad_pool |= then_state.bad_pool || else_state.bad_pool;
    state.bad_external |= then_state.bad_external || else_state.bad_external;
    state.released = then_state.released && else_state.released;
}

fn note_stmt_expr(stmt: &Statement<'_>, name: &str, state: &mut PathState) {
    let mut finder = CallFinder { name, state };
    finder.visit_statement(stmt);
}

fn note_expr(expr: &Expression<'_>, name: &str, state: &mut PathState) {
    let mut finder = CallFinder { name, state };
    finder.visit_expression(expr);
}

struct CallFinder<'a> {
    name: &'a str,
    state: &'a mut PathState,
}

impl<'a> Visit<'a> for CallFinder<'a> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        walk::walk_call_expression(self, call);
        if self.state.released {
            return;
        }
        classify_call(call, self.name, self.state);
    }
}
