use super::client_scope::BranchSnapshot;
use super::visit::TsCollector;
use oxc_ast::ast::{BlockStatement, TryStatement};
use oxc_ast_visit::Visit;

impl<'a> TsCollector<'a> {
    pub(super) fn walk_try_statement(&mut self, stmt: &TryStatement<'a>) {
        let before_reachable = self.reachable;
        let before = self.snapshot_scopes();
        let pushed_ret = stmt.finalizer.is_some();
        if pushed_ret {
            self.push_return_exit_frame();
            self.push_finalizer_jump_gate();
        }
        let has_catch = stmt.handler.is_some();
        let mut pushed_fin_throw = !has_catch && stmt.finalizer.is_some();
        if has_catch || pushed_fin_throw {
            self.push_throw_exit_frame();
        }
        self.visit_block_statement(&stmt.block);
        let try_reachable = self.reachable;
        if let Some(handler) = &stmt.handler {
            let caught_throws = self.pop_throw_exit_frame();
            let after_try = self.snapshot_scopes();
            self.join_snapshot(before);
            for snap in caught_throws {
                self.join_snapshot(snap);
            }
            if stmt.finalizer.is_some() && !self.throw_exit_frames.is_empty() {
                self.push_throw_exit_frame();
                pushed_fin_throw = true;
            }
            self.reachable = before_reachable;
            self.visit_catch_clause(handler);
            let catch_reachable = self.reachable;
            match (try_reachable, catch_reachable) {
                (true, true) => self.join_snapshot(after_try),
                (true, false) => {
                    self.swap_snapshot(after_try);
                }
                (false, true) | (false, false) => {}
            }
            self.reachable = try_reachable || catch_reachable;
        }
        let pending_returns = if pushed_ret {
            self.pop_return_exit_frame()
        } else {
            Vec::new()
        };
        let pending_throws = if pushed_fin_throw {
            self.pop_throw_exit_frame()
        } else {
            Vec::new()
        };
        let jumps = if pushed_ret {
            self.pop_finalizer_jump_gate()
        } else {
            Vec::new()
        };
        if let Some(finalizer) = &stmt.finalizer {
            self.walk_try_finalizer(finalizer, before_reachable, pending_returns, pending_throws);
            self.replay_jumps_through_finalizer(finalizer, jumps);
        }
    }

    fn replay_jumps_through_finalizer(
        &mut self,
        finalizer: &BlockStatement<'a>,
        jumps: Vec<super::exit_frames::DeferredJump>,
    ) {
        for jump in jumps {
            let saved = self.swap_snapshot(jump.snap);
            let saved_reachable = self.reachable;
            self.reachable = true;
            self.visit_block_statement(finalizer);
            if self.reachable {
                if jump.is_continue {
                    self.record_continue_exit(jump.label.as_deref());
                } else {
                    self.record_break_exit(jump.label.as_deref());
                }
            }
            self.swap_snapshot(saved);
            self.reachable = saved_reachable;
        }
    }

    fn walk_try_finalizer(
        &mut self,
        finalizer: &BlockStatement<'a>,
        before_reachable: bool,
        pending_returns: Vec<BranchSnapshot>,
        pending_throws: Vec<BranchSnapshot>,
    ) {
        let normal_reachable = self.reachable;
        let has_exits = !pending_returns.is_empty() || !pending_throws.is_empty();
        if normal_reachable {
            self.reachable = before_reachable;
            self.visit_block_statement(finalizer);
            let normal_after_reachable = self.reachable;
            if has_exits {
                let normal_after = self.snapshot_scopes();
                self.run_finalizer_exits(finalizer, before_reachable, pending_returns, true, true);
                self.run_finalizer_exits(finalizer, before_reachable, pending_throws, false, false);
                self.swap_snapshot(normal_after);
            }
            self.reachable = normal_after_reachable;
            return;
        }
        if !has_exits {
            self.reachable = before_reachable;
            self.visit_block_statement(finalizer);
            self.reachable = false;
            return;
        }
        self.run_finalizer_exits(finalizer, before_reachable, pending_returns, false, true);
        self.run_finalizer_exits(finalizer, before_reachable, pending_throws, false, false);
        self.reachable = false;
    }

    fn run_finalizer_exits(
        &mut self,
        finalizer: &BlockStatement<'a>,
        before_reachable: bool,
        exits: Vec<BranchSnapshot>,
        suppress_ops: bool,
        is_return: bool,
    ) {
        let mut iter = exits.into_iter();
        let Some(mut entry) = iter.next() else {
            return;
        };
        for snap in iter {
            entry.join_with(snap);
        }
        self.swap_snapshot(entry);
        let saved = suppress_ops.then(|| {
            (
                std::mem::take(&mut self.operations),
                self.wrapper_ops.clone(),
            )
        });
        self.reachable = before_reachable;
        self.visit_block_statement(finalizer);
        if let Some((ops, wrappers)) = saved {
            self.operations = ops;
            self.wrapper_ops = wrappers;
        }
        if self.reachable {
            if is_return {
                self.record_iife_return_exit();
            } else {
                self.record_throw_exit();
            }
        }
    }
}
