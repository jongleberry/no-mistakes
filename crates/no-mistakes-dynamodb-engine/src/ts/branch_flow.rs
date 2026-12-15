use super::visit::TsCollector;
use oxc_ast::ast::{BlockStatement, ForStatement, IfStatement, TryStatement};
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, Span};

impl<'a> TsCollector<'a> {
    pub(super) fn with_loop_scope(
        &mut self,
        span: Span,
        header: Option<Span>,
        walk_fn: impl FnOnce(&mut Self),
    ) {
        let before = self.snapshot_scopes();
        let before_reachable = self.reachable;
        self.loop_depth += 1;
        let prev_hdr = self.loop_header;
        self.loop_header = header;
        self.push_const_scope();
        self.push_command_scope();
        self.push_client_scope();
        self.scope_stack.push(span);
        walk_fn(self);
        self.scope_stack.pop();
        self.pop_client_scope();
        self.pop_command_scope();
        self.pop_const_scope();
        if self.reachable {
            self.join_snapshot(before);
        } else {
            self.swap_snapshot(before);
        }
        self.reachable = before_reachable;
        self.loop_depth -= 1;
        self.loop_header = prev_hdr;
    }

    pub(super) fn walk_c_style_for(&mut self, stmt: &ForStatement<'a>) {
        self.push_const_scope();
        self.push_command_scope();
        self.push_client_scope();
        if let Some(init) = &stmt.init {
            self.visit_for_statement_init(init);
        }
        let after_init = self.snapshot_scopes();
        let before_reachable = self.reachable;
        self.loop_depth += 1;
        let prev_hdr = self.loop_header;
        self.loop_header = stmt.test.as_ref().map(|t| t.span());
        self.scope_stack.push(stmt.span);
        if let Some(test) = &stmt.test {
            self.visit_expression(test);
        }
        if let Some(update) = &stmt.update {
            self.visit_expression(update);
        }
        self.visit_statement(&stmt.body);
        self.scope_stack.pop();
        self.loop_depth -= 1;
        self.loop_header = prev_hdr;
        if self.reachable {
            self.join_snapshot(after_init);
        } else {
            self.swap_snapshot(after_init);
        }
        self.reachable = before_reachable;
        self.pop_client_scope();
        self.pop_command_scope();
        self.pop_const_scope();
    }

    pub(super) fn walk_if_branches(&mut self, stmt: &IfStatement<'a>) {
        self.visit_expression(&stmt.test);
        let before_reachable = self.reachable;
        let before = self.snapshot_scopes();
        self.visit_statement(&stmt.consequent);
        let then_reachable = self.reachable;
        if let Some(alt) = &stmt.alternate {
            let after_then = self.swap_snapshot(before);
            self.reachable = before_reachable;
            self.visit_statement(alt);
            let else_reachable = self.reachable;
            match (then_reachable, else_reachable) {
                (true, true) => self.join_snapshot(after_then),
                (true, false) => {
                    self.swap_snapshot(after_then);
                }
                (false, true) | (false, false) => {}
            }
            self.reachable = then_reachable || else_reachable;
        } else {
            if then_reachable {
                self.join_snapshot(before);
            } else {
                self.swap_snapshot(before);
            }
            self.reachable = before_reachable;
        }
    }

    pub(super) fn walk_try_statement(&mut self, stmt: &TryStatement<'a>) {
        let before_reachable = self.reachable;
        let before = self.snapshot_scopes();
        let pushed_frame = stmt.finalizer.is_some() && !self.return_exit_frames.is_empty();
        if pushed_frame {
            self.push_return_exit_frame();
        }
        self.visit_block_statement(&stmt.block);
        let try_reachable = self.reachable;
        if let Some(handler) = &stmt.handler {
            let after_try = self.snapshot_scopes();
            self.join_snapshot(before);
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
        let pending_returns = if pushed_frame {
            self.pop_return_exit_frame()
        } else {
            Vec::new()
        };
        if let Some(finalizer) = &stmt.finalizer {
            self.walk_try_finalizer(finalizer, before_reachable, pending_returns);
        }
    }

    fn walk_try_finalizer(
        &mut self,
        finalizer: &BlockStatement<'a>,
        before_reachable: bool,
        pending_returns: Vec<super::client_scope::BranchSnapshot>,
    ) {
        let normal_reachable = self.reachable;
        let mut iter = pending_returns.into_iter();
        let Some(mut ret_entry) = iter.next() else {
            self.reachable = before_reachable;
            self.visit_block_statement(finalizer);
            if self.reachable {
                self.reachable = normal_reachable;
            }
            return;
        };
        for snap in iter {
            ret_entry.join_with(snap);
        }
        if !normal_reachable {
            self.swap_snapshot(ret_entry);
            self.reachable = before_reachable;
            self.visit_block_statement(finalizer);
            if self.reachable {
                self.record_iife_return_exit();
                self.reachable = false;
            }
            return;
        }
        self.reachable = before_reachable;
        self.visit_block_statement(finalizer);
        let normal_after_reachable = self.reachable;
        let normal_after = self.swap_snapshot(ret_entry);
        let saved_ops = std::mem::take(&mut self.operations);
        let saved_wrappers = self.wrapper_ops.clone();
        self.reachable = before_reachable;
        self.visit_block_statement(finalizer);
        self.operations = saved_ops;
        self.wrapper_ops = saved_wrappers;
        if self.reachable {
            self.record_iife_return_exit();
        }
        self.swap_snapshot(normal_after);
        self.reachable = normal_after_reachable;
    }
}
