use super::client_scope::BranchSnapshot;
use super::literals::unwrap_ast;
use super::visit::TsCollector;
use oxc_ast::ast::{Expression, ForStatement, IfStatement, SwitchStatement};
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, Span};

pub(super) fn is_unconditional_test(test: Option<&Expression<'_>>) -> bool {
    match test.map(unwrap_ast) {
        None => true,
        Some(Expression::BooleanLiteral(b)) => b.value,
        _ => false,
    }
}

impl<'a> TsCollector<'a> {
    fn finish_loop_exits(
        &mut self,
        entry: BranchSnapshot,
        before_reachable: bool,
        always_true: bool,
    ) {
        let (break_exits, continue_exits) = self.pop_break_exit_frame();
        if always_true {
            let mut iter = break_exits.into_iter();
            if let Some(first) = iter.next() {
                self.swap_snapshot(first);
                for snap in iter {
                    self.join_snapshot(snap);
                }
                self.reachable = before_reachable;
            } else {
                self.swap_snapshot(entry);
                self.reachable = false;
            }
            return;
        }
        if self.reachable {
            self.join_snapshot(entry);
        } else {
            self.swap_snapshot(entry);
        }
        for snap in break_exits.into_iter().chain(continue_exits) {
            self.join_snapshot(snap);
        }
        self.reachable = before_reachable;
    }

    pub(super) fn with_loop_scope(
        &mut self,
        span: Span,
        header: Option<Span>,
        always_true: bool,
        walk_fn: impl FnOnce(&mut Self),
    ) {
        let label = self.pending_label.take();
        let before = self.snapshot_scopes();
        let before_reachable = self.reachable;
        self.push_break_exit_frame(label, true);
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
        self.finish_loop_exits(before, before_reachable, always_true);
        self.loop_depth -= 1;
        self.loop_header = prev_hdr;
    }

    pub(super) fn walk_c_style_for(&mut self, stmt: &ForStatement<'a>) {
        let label = self.pending_label.take();
        let always_true = is_unconditional_test(stmt.test.as_ref());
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
        self.finish_loop_exits(after_init, before_reachable, always_true);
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

    pub(super) fn walk_switch_statement(&mut self, stmt: &SwitchStatement<'a>) {
        let label = self.pending_label.take();
        self.visit_expression(&stmt.discriminant);
        let before_reachable = self.reachable;
        let entry = self.snapshot_scopes();
        let (base_const, base_cmd, base_client) = (
            self.const_shadow_scopes.len(),
            self.command_var_scopes.len(),
            self.client_var_scopes.len(),
        );
        self.push_break_exit_frame(label, false);
        self.push_const_scope();
        self.push_command_scope();
        self.push_client_scope();
        self.push_paginator_scope();
        let switch_entry = self.snapshot_scopes();
        let has_default = stmt.cases.iter().any(|c| c.test.is_none());
        let mut fallthrough: Option<BranchSnapshot> = None;
        for case in &stmt.cases {
            self.swap_snapshot(switch_entry.clone());
            self.reachable = before_reachable;
            if let Some(test) = &case.test {
                self.visit_expression(test);
            }
            if let Some(prev) = fallthrough.take() {
                self.join_snapshot(prev);
            }
            for s in &case.consequent {
                self.visit_statement(s);
            }
            if self.reachable {
                fallthrough = Some(self.snapshot_scopes());
            }
        }
        let fallthrough_outer = fallthrough.map(|ft| {
            self.swap_snapshot(ft);
            self.snapshot_at_depth(base_const, base_cmd, base_client)
        });
        self.pop_paginator_scope();
        self.pop_client_scope();
        self.pop_command_scope();
        self.pop_const_scope();
        let (mut exits, _) = self.pop_break_exit_frame();
        if let Some(ft_outer) = fallthrough_outer {
            exits.push(ft_outer);
        }
        if !has_default && before_reachable {
            exits.push(entry.clone());
        }
        let mut iter = exits.into_iter();
        if let Some(first) = iter.next() {
            self.swap_snapshot(first);
            for snap in iter {
                self.join_snapshot(snap);
            }
            self.reachable = before_reachable;
        } else {
            self.swap_snapshot(entry);
            self.reachable = false;
        }
    }
}
