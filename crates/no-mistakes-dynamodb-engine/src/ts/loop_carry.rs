mod condition;
use super::client_scope::BranchSnapshot;
use super::visit::TsCollector;
use oxc_ast::ast::{Expression, ForStatement};
use oxc_ast_visit::Visit;

impl<'a> TsCollector<'a> {
    pub(super) fn walk_c_style_for(&mut self, stmt: &ForStatement<'a>) {
        let label = self.pending_label.take();
        let always_true = super::branch_flow::is_unconditional_test(stmt.test.as_ref());
        self.push_const_scope();
        self.push_command_scope();
        self.push_client_scope();
        if let Some(init) = &stmt.init {
            self.visit_for_statement_init(init);
        }
        let after_init = self.snapshot_scopes();
        let before_reachable = self.reachable;
        self.push_break_exit_frame(label, true);
        self.loop_depth += 1;
        self.forget_absent_members_set_in(stmt.span);
        self.scope_stack.push(stmt.span);
        self.walk_for_iteration(stmt);
        // The update runs after a finished iteration, not before a first-iteration break.
        self.replay_carried_iteration(stmt.update.as_ref(), &mut |this| {
            this.walk_for_iteration(stmt);
        });
        self.scope_stack.pop();
        self.loop_depth -= 1;
        self.finish_loop_exits(after_init, before_reachable, always_true);
        self.pop_client_scope();
        self.pop_command_scope();
        self.pop_const_scope();
    }

    pub(super) fn walk_do_iteration(&mut self, stmt: &oxc_ast::ast::DoWhileStatement<'a>) {
        self.visit_statement(&stmt.body);
        // A continue reaches the condition, including assignments in the test.
        let frame = self.break_exit_frames.last_mut().expect("do loop frame");
        for exit in std::mem::take(&mut frame.continue_exits) {
            if self.reachable {
                self.join_snapshot(exit);
            } else {
                self.install_loop_head(exit);
                self.reachable = true;
            }
        }
        if !self.reachable {
            return;
        }
        let (repeat, exit) = self.do_test(&stmt.test);
        if let Some(exit) = exit {
            self.swap_snapshot(exit);
            self.record_break_exit(None);
        }
        self.reachable = repeat.is_some();
        if let Some(repeat) = repeat {
            self.swap_snapshot(repeat);
        }
    }

    fn walk_for_iteration(&mut self, stmt: &ForStatement<'a>) {
        if let Some(test) = &stmt.test {
            self.visit_expression(test);
        }
        self.visit_statement(&stmt.body);
    }

    pub(super) fn replay_carried_iteration(
        &mut self,
        update: Option<&Expression<'a>>,
        walk_fn: &mut impl FnMut(&mut Self),
    ) {
        let mut carried = {
            let Some(frame) = self.break_exit_frames.last_mut() else {
                return;
            };
            std::mem::take(&mut frame.continue_exits)
        };
        if self.reachable {
            let (const_depth, cmd_depth, client_depth) = {
                let frame = self.break_exit_frames.last().expect("loop frame");
                (frame.const_depth, frame.cmd_depth, frame.client_depth)
            };
            carried.push(self.snapshot_at_depth(const_depth, cmd_depth, client_depth));
        }
        let Some(mut head) = carried.pop() else {
            return;
        };
        for snap in carried {
            head.join_with(snap);
        }
        if let Some(update) = update {
            head = self.state_after_update(head, update);
        }
        let saved_ops = std::mem::take(&mut self.operations);
        let saved_wrappers = self.wrapper_ops.clone();
        self.install_loop_head(head);
        self.reachable = true;
        walk_fn(self);
        self.operations = saved_ops;
        self.wrapper_ops = saved_wrappers;
    }

    fn state_after_update(
        &mut self,
        head: BranchSnapshot,
        update: &Expression<'a>,
    ) -> BranchSnapshot {
        let saved = self.swap_snapshot(head);
        let saved_reachable = self.reachable;
        self.reachable = true;
        self.visit_expression(update);
        let updated = self.snapshot_scopes();
        self.swap_snapshot(saved);
        self.reachable = saved_reachable;
        updated
    }

    fn install_loop_head(&mut self, head: BranchSnapshot) {
        let (const_depth, cmd_depth, client_depth) = {
            let frame = self.break_exit_frames.last().expect("loop frame");
            (frame.const_depth, frame.cmd_depth, frame.client_depth)
        };
        self.consts = head.consts;
        for scope in self.const_shadow_scopes.iter_mut().skip(const_depth) {
            scope.clear();
        }
        let cmd_extra = self.command_var_scopes.split_off(cmd_depth);
        self.command_var_scopes = head.cmds;
        self.command_var_scopes
            .extend(cmd_extra.into_iter().map(|mut scope| {
                scope.clear();
                scope
            }));
        let client_extra = self.client_var_scopes.split_off(client_depth);
        self.client_var_scopes = head.clients;
        self.client_var_scopes
            .extend(client_extra.into_iter().map(|mut scope| {
                scope.clear();
                scope
            }));
    }
}
