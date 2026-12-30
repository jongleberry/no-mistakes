use super::literals::unwrap_ast;
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{AssignmentTarget, Expression, Statement, TryStatement};
use oxc_ast_visit::Visit;

impl FlowIndex {
    pub(super) fn walk_batch_try(&mut self, stmt: &TryStatement<'_>) {
        if let Some(scope) = self.active() {
            scope.protected_depth += 1;
            scope.retry |= stmt.handler.is_some();
            scope.batch_paths.unsupported |= stmt.handler.is_some();
        }
        let continues = self.batch_paths().map_or(0, |paths| paths.continuing.len());
        let switch_breaks = self.pending_switch_breaks();
        let track_catch = self.current.is_none() && stmt.handler.is_some();
        let before_live = self.cursor_flow.live;
        let before_try = (!track_catch && stmt.handler.is_some()).then(|| {
            (
                self.mutations.clone(),
                self.cursor_flow.keys.clone(),
                before_live,
            )
        });
        if track_catch {
            self.begin_cursor_catch();
        }
        let protected = self.enter_cursor_try();
        let tail = stmt.handler.is_some() && self.in_cleanup();
        if let Some((prefix, exit)) = tail.then(|| return_tail(&stmt.block.body)).flatten() {
            // A throw can reach the local catch only before the nonthrowing
            // return tail. Its assignments cannot reach a saved continue.
            self.push();
            for statement in prefix {
                self.visit_statement(statement);
            }
            self.with_exit(true, |flow| {
                for statement in exit {
                    flow.visit_statement(statement);
                }
            });
            self.pop();
        } else {
            self.visit_block_statement(&stmt.block);
        }
        if let Some(handler) = &stmt.handler {
            if track_catch {
                self.visit_cursor_catch(stmt, handler);
            } else if let Some((mut catch_muts, _, catch_live)) = before_try {
                let after_muts = std::mem::take(&mut self.mutations);
                let after_keys = std::mem::take(&mut self.cursor_flow.keys);
                let after_live = self.cursor_flow.live;
                let mut catch_keys = rustc_hash::FxHashMap::default();
                crate::flow_index::cursor_loop::join_cursor_state(
                    &mut catch_muts,
                    &mut catch_keys,
                    after_muts.clone(),
                    rustc_hash::FxHashMap::default(),
                );
                self.mutations = catch_muts;
                self.cursor_flow.keys.clear();
                self.cursor_flow.live = catch_live;
                self.visit_catch_clause(handler);
                self.cursor_flow.live = crate::flow_index::cursor_loop::join_live_cursor(
                    &mut self.mutations,
                    &mut self.cursor_flow.keys,
                    self.cursor_flow.live,
                    after_muts,
                    after_keys,
                    after_live,
                );
            } else {
                self.visit_catch_clause(handler);
            }
        }
        self.leave_cursor_try(protected);
        if let Some(scope) = self.active() {
            scope.protected_depth -= 1;
        }
        let crossed_switch = self.pending_switch_breaks() > switch_breaks;
        if let Some(finalizer) = &stmt.finalizer {
            // Straight-line assignments preserve path order and count. Run just
            // the protected continues through them alongside normal fallthrough.
            let straight = finalizer.body.iter().all(|stmt| direct_assignment(stmt)
                || matches!(stmt, Statement::ExpressionStatement(e) if self.timers.awaited(&e.expression)));
            let split = self.batch_paths().and_then(|paths| {
                paths.unsupported |= crossed_switch && !finalizer.body.is_empty();
                if paths.continuing.len() <= continues || paths.unsupported {
                    return None;
                }
                if !straight {
                    paths.unsupported = true;
                    return None;
                }
                let split = paths.live.len();
                paths.live.extend(paths.continuing.drain(continues..));
                Some(split)
            });
            let saved_live = self.cursor_flow.live;
            if before_live {
                self.cursor_flow.live = true;
            }
            self.try_edges(stmt);
            if self.cursor_flow.live {
                self.cursor_flow.live = saved_live;
            }
            if let (Some(split), Some(paths)) = (split, self.batch_paths()) {
                paths.continuing.extend(paths.live.drain(split..));
            }
        }
    }

    fn pending_switch_breaks(&mut self) -> usize {
        self.batch_paths()
            .map_or(0, |paths| paths.switches.iter().map(Vec::len).sum())
    }
}

fn direct_assignment(stmt: &Statement<'_>) -> bool {
    let Statement::ExpressionStatement(expr) = stmt else {
        return false;
    };
    let Expression::AssignmentExpression(assign) = unwrap_ast(&expr.expression) else {
        return false;
    };
    assign.operator.is_assign()
        && matches!(assign.left, AssignmentTarget::AssignmentTargetIdentifier(_))
        && match unwrap_ast(&assign.right) {
            Expression::Identifier(_) => true,
            Expression::StaticMemberExpression(member) => {
                matches!(unwrap_ast(&member.object), Expression::Identifier(_))
            }
            _ => false,
        }
}

fn return_tail<'a>(
    body: &'a [Statement<'a>],
) -> Option<(&'a [Statement<'a>], &'a [Statement<'a>])> {
    let (Statement::ReturnStatement(ret), prior) = body.split_last()? else {
        return None;
    };
    let simple = |expr: &Expression<'_>| {
        let value = unwrap_ast(expr);
        value.is_literal() || value.is_identifier_reference()
    };
    let mut split = prior.len();
    if ret.argument.as_ref().is_none_or(simple) {
        while let Some(Statement::ExpressionStatement(stmt)) = prior[..split].last() {
            let Expression::AssignmentExpression(write) = unwrap_ast(&stmt.expression) else {
                break;
            };
            if !write.operator.is_assign()
                || !matches!(write.left, AssignmentTarget::AssignmentTargetIdentifier(_))
                || !simple(&write.right)
            {
                break;
            }
            split -= 1;
        }
    }
    Some(body.split_at(split))
}
