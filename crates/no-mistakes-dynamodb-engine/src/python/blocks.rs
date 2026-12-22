use super::bindings::{Binding, Scope};
use super::operations::LoopState;
use super::retry;
use super::scope_flow::Flow;
use super::{bindings, paginator, scope_flow, Walker};
use ruff_python_ast::{Expr, StmtFor, StmtWhile, StmtWith};

pub(super) fn assign_binding(target: &Expr, bound: Option<Binding>, scope: &mut Scope) {
    match target {
        Expr::Name(name) => {
            scope.insert(name.id.to_string(), bound.unwrap_or(Binding::Local));
        }
        _ => bindings::hide_target(target, scope),
    }
}

impl Walker<'_> {
    pub(super) fn visit_with(&mut self, node: &StmtWith, scope: &mut Scope) -> bool {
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
        self.with_body(&node.body, scope, ())
    }

    pub(super) fn visit_for(&mut self, node: &StmtFor, scope: &mut Scope) -> bool {
        let mut page_iter = false;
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
                page_iter = true;
            }
        }
        if page_iter {
            scope_flow::apply_walrus(&node.iter, scope, false, bindings::resolve_expr);
        } else {
            self.eval_expr(&node.iter, scope, false);
        }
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
        let live = self.in_loop(LoopState::For, |w| w.stmts(&node.body, &mut body_scope));
        let exits = self.loop_exits.take().unwrap_or_default();
        self.loop_exits = prev_exits;
        self.retry = prev_retry;
        let normal =
            scope_flow::loop_else_entry(scope, live.then_some(body_scope), &exits, non_empty);
        self.finish_loop(scope, normal, exits, &node.orelse, ())
    }

    pub(super) fn visit_while(&mut self, node: &StmtWhile, scope: &mut Scope) -> bool {
        self.eval_expr(&node.test, scope, false);
        let mut body_scope = scope.clone();
        let prev_retry = self.retry;
        if !self.collect_only {
            self.retry = retry::inside(&node.body, false, &body_scope, None);
        }
        let prev_exits = self.loop_exits.replace(scope_flow::LoopExits::default());
        let live = self.in_loop(LoopState::While, |w| w.stmts(&node.body, &mut body_scope));
        let exits = self.loop_exits.take().unwrap_or_default();
        self.loop_exits = prev_exits;
        self.retry = prev_retry;
        self.finish_while(node, scope, live.then_some(body_scope), exits, ())
    }
}

impl Flow<bindings::Binding, ()> for Walker<'_> {
    fn block(&mut self, body: &[ruff_python_ast::Stmt], scope: &mut Scope, _: ()) -> bool {
        self.stmts(body, scope)
    }
    fn test(&mut self, expr: &Expr, scope: &mut Scope, _: ()) {
        self.eval_expr(expr, scope, false);
    }
    fn guard_effect(&self, expr: &Expr, scope: &mut Scope) {
        scope_flow::apply_walrus(expr, scope, true, bindings::resolve_expr);
    }
    fn exceptions(&mut self) -> &mut scope_flow::Exceptions<bindings::Binding> {
        &mut self.try_states
    }
    fn loops(&mut self) -> &mut Option<scope_flow::LoopExits<bindings::Binding>> {
        &mut self.loop_exits
    }
    fn collecting(&mut self) -> &mut bool {
        &mut self.collect_only
    }
}
