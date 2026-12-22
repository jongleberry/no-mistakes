use super::bindings::{Binding, Scope};
use super::operations::LoopState;
use super::retry;
use super::{bindings, paginator, scope_flow, Walker};
use ruff_python_ast::{
    ExceptHandler, Expr, StmtFor, StmtIf, StmtMatch, StmtTry, StmtWhile, StmtWith,
};

pub(super) fn assign_binding(target: &Expr, bound: Option<Binding>, scope: &mut Scope) {
    match (target, bound) {
        (Expr::Name(name), Some(binding)) => {
            scope.insert(name.id.to_string(), binding);
        }
        _ => bindings::hide_target(target, scope),
    }
}

impl Walker<'_> {
    pub(super) fn visit_if(&mut self, node: &StmtIf, scope: &mut Scope) {
        self.eval_expr(&node.test, scope, false);
        let mut then_scope = scope.clone();
        self.stmts(&node.body, &mut then_scope);
        let mut paths = vec![then_scope];
        let mut fallthrough = scope.clone();
        let mut has_else = false;
        for clause in &node.elif_else_clauses {
            if let Some(test) = &clause.test {
                self.eval_expr(test, &mut fallthrough, false);
                let mut branch = fallthrough.clone();
                self.stmts(&clause.body, &mut branch);
                paths.push(branch);
            } else {
                self.stmts(&clause.body, &mut fallthrough);
                paths.push(fallthrough.clone());
                has_else = true;
            }
        }
        if !has_else {
            paths.push(fallthrough);
        }
        *scope = scope_flow::merge_scopes(&paths);
    }

    pub(super) fn visit_with(&mut self, node: &StmtWith, scope: &mut Scope) {
        for item in &node.items {
            let bound = item
                .optional_vars
                .as_ref()
                .and_then(|_| bindings::resolve_expr(&item.context_expr, scope));
            self.eval_expr(&item.context_expr, scope, false);
            if let Some(var) = &item.optional_vars {
                self.eval_target(var, scope, false);
                assign_binding(var, bound, scope);
            }
        }
        self.stmts(&node.body, scope);
    }

    pub(super) fn visit_try(&mut self, node: &StmtTry, scope: &mut Scope) {
        let mut body_scope = scope.clone();
        let prev_try = self.try_states.replace(scope.clone());
        self.stmts(&node.body, &mut body_scope);
        let mut except_entry = self.try_states.take().unwrap_or_else(|| body_scope.clone());
        if except_entry != body_scope {
            except_entry = scope_flow::merge_scopes(&[except_entry, body_scope.clone()]);
        }
        self.try_states = prev_try;
        scope_flow::record_if_active(&mut self.try_states, &except_entry);
        let mut normal_scope = body_scope;
        self.stmts(&node.orelse, &mut normal_scope);
        let mut paths = vec![normal_scope];
        for handler in &node.handlers {
            let ExceptHandler::ExceptHandler(h) = handler;
            let mut inner = except_entry.clone();
            if let Some(ty) = &h.type_ {
                self.eval_expr(ty, &mut inner, false);
            }
            if let Some(name) = &h.name {
                inner.remove(name.as_str());
            }
            self.stmts(&h.body, &mut inner);
            if let Some(name) = &h.name {
                inner.remove(name.as_str());
            }
            paths.push(inner);
        }
        let mut post_try = scope_flow::merge_scopes(&paths);
        self.stmts(&node.finalbody, &mut post_try);
        *scope = post_try;
    }

    pub(super) fn visit_match(&mut self, node: &StmtMatch, scope: &mut Scope) {
        self.eval_expr(&node.subject, scope, false);
        let mut paths = Vec::new();
        let mut exhaustive = false;
        for case in &node.cases {
            let mut case_scope = scope.clone();
            scope_flow::hide_pattern(&case.pattern, &mut case_scope);
            if let Some(guard) = &case.guard {
                self.expr(guard, &case_scope);
                scope_flow::apply_walrus(guard, &mut case_scope, false, bindings::resolve_expr);
                scope_flow::apply_walrus(guard, scope, true, bindings::resolve_expr);
            }
            self.stmts(&case.body, &mut case_scope);
            paths.push(case_scope);
            if case.guard.is_none() && scope_flow::is_irrefutable_pattern(&case.pattern) {
                exhaustive = true;
            }
        }
        if !exhaustive {
            paths.push(scope.clone());
        }
        *scope = scope_flow::merge_scopes(&paths);
    }

    pub(super) fn visit_for(&mut self, node: &StmtFor, scope: &mut Scope) {
        if !self.collect_only {
            if let Some((kind, call, enum_index)) =
                paginator::paginate_loop_iter(&node.iter, &node.target, scope)
            {
                let bounded = paginator::is_bounded_loop(&node.body, enum_index.as_deref(), scope);
                self.record_paginate(call, kind, scope, !bounded);
            } else if let Some((op_idx, enum_index)) =
                paginator::page_iter_loop(&node.iter, &node.target, scope)
            {
                let bounded = paginator::is_bounded_loop(&node.body, enum_index.as_deref(), scope);
                self.finish_page_iter(op_idx, bounded);
            } else {
                self.expr(&node.iter, scope);
            }
        }
        scope_flow::apply_walrus(&node.iter, scope, false, bindings::resolve_expr);
        let non_empty = scope_flow::is_non_empty_iter(&node.iter);
        self.eval_target(&node.target, scope, !non_empty);
        let mut target_scope = scope.clone();
        scope_flow::hide_target(&node.target, &mut target_scope);
        let mut body_scope = target_scope.clone();
        let prev_retry = self.retry;
        if !self.collect_only {
            self.retry = retry::inside(
                &node.body,
                retry::bounded(&node.iter, scope),
                &body_scope,
                Some(&node.target),
            );
        }
        let prev_exits = self.loop_exits.replace(scope_flow::LoopExits::default());
        self.in_loop(LoopState::For, |w| w.stmts(&node.body, &mut body_scope));
        let exits = self.loop_exits.take().unwrap_or_default();
        self.loop_exits = prev_exits;
        self.retry = prev_retry;
        let has_else = !node.orelse.is_empty();
        let mut normal_end = scope_flow::loop_else_entry(scope, &body_scope, &exits, non_empty);
        if has_else {
            self.stmts(&node.orelse, &mut normal_end);
        }
        *scope = scope_flow::finish_loop(normal_end, body_scope, exits, has_else);
    }

    pub(super) fn visit_while(&mut self, node: &StmtWhile, scope: &mut Scope) {
        self.eval_expr(&node.test, scope, false);
        let mut body_scope = scope.clone();
        let prev_retry = self.retry;
        if !self.collect_only {
            self.retry = retry::inside(&node.body, false, &body_scope, None);
        }
        let prev_exits = self.loop_exits.replace(scope_flow::LoopExits::default());
        self.in_loop(LoopState::While, |w| w.stmts(&node.body, &mut body_scope));
        let exits = self.loop_exits.take().unwrap_or_default();
        self.loop_exits = prev_exits;
        self.retry = prev_retry;
        let has_else = !node.orelse.is_empty();
        let mut normal_end = scope_flow::loop_else_entry(scope, &body_scope, &exits, false);
        if has_else {
            self.stmts(&node.orelse, &mut normal_end);
        }
        *scope = scope_flow::finish_loop(normal_end, body_scope, exits, has_else);
    }
}
