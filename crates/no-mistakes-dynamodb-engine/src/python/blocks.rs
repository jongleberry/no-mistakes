use super::bindings::Scope;
use super::operations::LoopState;
use super::{assigns, bindings, paginator, Walker};
use ruff_python_ast::{
    ExceptHandler, StmtClassDef, StmtFor, StmtFunctionDef, StmtIf, StmtMatch, StmtTry, StmtWhile,
    StmtWith,
};
use std::collections::HashSet;

impl Walker<'_> {
    pub(super) fn visit_function(&mut self, node: &StmtFunctionDef, scope: &mut Scope) {
        node.decorator_list
            .iter()
            .for_each(|d| self.expr(&d.expression, scope));
        let mut inner = scope.clone();
        bindings::hide_params(&node.parameters, &mut inner);
        self.in_loop(LoopState::None, |w| w.stmts(&node.body, &mut inner));
        scope.remove(node.name.as_str());
    }

    pub(super) fn visit_class(&mut self, node: &StmtClassDef, scope: &mut Scope) {
        node.decorator_list
            .iter()
            .for_each(|d| self.expr(&d.expression, scope));
        let mut inner = scope.clone();
        self.in_loop(LoopState::None, |w| w.stmts(&node.body, &mut inner));
        scope.remove(node.name.as_str());
    }

    pub(super) fn visit_if(&mut self, node: &StmtIf, scope: &mut Scope) {
        self.expr(&node.test, scope);
        self.stmts(&node.body, &mut scope.clone());
        let mut assigned = HashSet::new();
        assigns::collect_assigned(&node.body, &mut assigned);
        for clause in &node.elif_else_clauses {
            if let Some(test) = &clause.test {
                self.expr(test, scope);
            }
            self.stmts(&clause.body, &mut scope.clone());
            assigns::collect_assigned(&clause.body, &mut assigned);
        }
        scope.retain(|key, _| !assigned.contains(key.as_str()));
    }

    pub(super) fn visit_with(&mut self, node: &StmtWith, scope: &mut Scope) {
        let mut inner = scope.clone();
        for item in &node.items {
            self.expr(&item.context_expr, &inner);
            if let Some(var) = &item.optional_vars {
                let bound = bindings::resolve_expr(&item.context_expr, &inner);
                self.assign_target(var, bound, &mut inner);
            }
        }
        self.stmts(&node.body, &mut inner);
        assigns::invalidate(&node.body, scope);
    }

    pub(super) fn visit_try(&mut self, node: &StmtTry, scope: &mut Scope) {
        let mut assigned = HashSet::new();
        for body in [&node.body, &node.orelse, &node.finalbody] {
            self.stmts(body, &mut scope.clone());
            assigns::collect_assigned(body, &mut assigned);
        }
        for handler in &node.handlers {
            let ExceptHandler::ExceptHandler(h) = handler;
            let mut inner = scope.clone();
            if let Some(name) = &h.name {
                inner.remove(name.as_str());
                assigned.insert(name.to_string());
            }
            self.stmts(&h.body, &mut inner);
            assigns::collect_assigned(&h.body, &mut assigned);
        }
        scope.retain(|key, _| !assigned.contains(key.as_str()));
    }

    pub(super) fn visit_match(&mut self, node: &StmtMatch, scope: &mut Scope) {
        self.expr(&node.subject, scope);
        for case in &node.cases {
            self.stmts(&case.body, &mut scope.clone());
            assigns::invalidate(&case.body, scope);
        }
    }

    pub(super) fn visit_for(&mut self, node: &StmtFor, scope: &mut Scope) {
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
        let mut inner = scope.clone();
        bindings::hide_target(&node.target, &mut inner);
        self.in_loop(LoopState::For, |w| w.stmts(&node.body, &mut inner));
        self.stmts(&node.orelse, &mut scope.clone());
        assigns::invalidate(&node.body, scope);
        assigns::invalidate(&node.orelse, scope);
    }

    pub(super) fn visit_while(&mut self, node: &StmtWhile, scope: &mut Scope) {
        self.expr(&node.test, scope);
        let mut inner = scope.clone();
        self.in_loop(LoopState::While, |w| w.stmts(&node.body, &mut inner));
        self.stmts(&node.orelse, &mut scope.clone());
        assigns::invalidate(&node.body, scope);
        assigns::invalidate(&node.orelse, scope);
    }
}
