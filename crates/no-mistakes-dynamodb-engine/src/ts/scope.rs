use super::literals::{capture_static_expr, StaticExpr};
use super::visit::TsCollector;
use crate::facts::DynamoOpKind;
use oxc_ast::ast::{AssignmentExpression, AssignmentTarget, Expression, FormalParameters};
use oxc_ast_visit::Visit;
use rustc_hash::FxHashMap;

pub(super) type CommandVarEntry = (DynamoOpKind, Option<StaticExpr>);

impl<'a> TsCollector<'a> {
    pub(super) fn push_command_scope(&mut self) {
        self.command_var_scopes.push(FxHashMap::default());
    }

    pub(super) fn pop_command_scope(&mut self) {
        self.command_var_scopes.pop();
    }

    pub(super) fn bind_command_var(&mut self, name: String, entry: Option<CommandVarEntry>) {
        if let Some(scope) = self.command_var_scopes.last_mut() {
            scope.insert(name, entry);
        }
    }

    pub(super) fn invalidate_outer_command_var(&mut self, name: &str) {
        for scope in self.command_var_scopes.iter_mut().rev() {
            if let Some(slot) = scope.get_mut(name) {
                *slot = None;
            }
        }
    }

    pub(super) fn lookup_command_var(&self, name: &str) -> Option<CommandVarEntry> {
        for scope in self.command_var_scopes.iter().rev() {
            if let Some(entry) = scope.get(name) {
                return entry.clone();
            }
        }
        None
    }

    pub(super) fn record_command_binding(&mut self, name: &str, init: &Expression<'_>) {
        if let Some((op, input)) = self.match_command_new(init) {
            let captured = input.map(|e| capture_static_expr(e, &self.consts));
            self.bind_command_var(name.to_owned(), Some((op, captured)));
        } else {
            self.bind_command_var(name.to_owned(), None);
        }
    }

    pub(super) fn record_assignment_binding(&mut self, assign: &AssignmentExpression<'_>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left {
            let name = id.name.as_str();
            self.consts.remove(name);
            self.record_command_binding(name, &assign.right);
        }
    }

    pub(super) fn with_function_scope(
        &mut self,
        params: &FormalParameters<'a>,
        walk_fn: impl FnOnce(&mut Self),
    ) {
        let saved_consts = self.consts.clone();
        let saved_shadows = std::mem::take(&mut self.const_shadow_scopes);
        self.push_command_scope();
        let patterns = params
            .items
            .iter()
            .map(|param| &param.pattern)
            .chain(params.rest.iter().map(|rest| &rest.rest.argument));
        for id in patterns.flat_map(|pattern| pattern.get_binding_identifiers()) {
            self.consts
                .insert(id.name.as_str().to_owned(), StaticExpr::Dynamic);
            self.bind_command_var(id.name.as_str().to_owned(), None);
        }
        walk_fn(self);
        self.pop_command_scope();
        self.const_shadow_scopes = saved_shadows;
        self.consts = saved_consts;
    }

    pub(super) fn push_paginator_scope(&mut self) {
        self.local_paginator_scopes.push(FxHashMap::default());
    }

    fn record_deferred_paginator(&mut self, (op, span, captured): super::LocalPaginatorEntry) {
        let prev_fn = self.current_fn.take();
        self.record_captured_op(span, op, captured, None);
        self.current_fn = prev_fn;
    }

    pub(super) fn pop_paginator_scope(&mut self) {
        let Some(scope) = self.local_paginator_scopes.pop() else {
            return;
        };
        let mut pending: Vec<_> = scope.into_values().collect();
        pending.sort_by_key(|(_, span, _)| span.start);
        for entry in pending {
            self.record_deferred_paginator(entry);
        }
    }

    pub(super) fn insert_local_paginator(
        &mut self,
        name: String,
        entry: super::LocalPaginatorEntry,
    ) {
        let scope = self.local_paginator_scopes.last_mut();
        if let Some(old) = scope.and_then(|s| s.insert(name, entry)) {
            self.record_deferred_paginator(old);
        }
    }

    pub(super) fn take_local_paginator(
        &mut self,
        name: &str,
    ) -> Option<super::LocalPaginatorEntry> {
        for scope in self.local_paginator_scopes.iter_mut().rev() {
            if let Some(found) = scope.remove(name) {
                return Some(found);
            }
        }
        None
    }

    pub(super) fn visit_for_await_paginator(
        &mut self,
        stmt: &oxc_ast::ast::ForOfStatement<'a>,
    ) -> bool {
        use oxc_span::GetSpan;
        if let Expression::CallExpression(call) = &stmt.right {
            if let Some(op) = self.match_paginator_call(call) {
                let span = call.span;
                let arg = call.arguments.get(1).and_then(|a| a.as_expression());
                self.for_await_paginator = true;
                self.with_loop_scope(stmt.span, Some(stmt.right.span()), |this| {
                    this.record_op(span, op, arg, None);
                    this.for_await_paginator = false;
                    this.walk_for_left(&stmt.left);
                    this.visit_statement(&stmt.body);
                });
                return true;
            }
        } else if let Expression::Identifier(id) = &stmt.right {
            if let Some((op, call_span, captured)) = self.take_local_paginator(id.name.as_str()) {
                self.for_await_paginator = true;
                self.with_loop_scope(stmt.span, Some(stmt.right.span()), |this| {
                    this.record_captured_op(call_span, op, captured, None);
                    this.for_await_paginator = false;
                    this.walk_for_left(&stmt.left);
                    this.visit_statement(&stmt.body);
                });
                return true;
            }
        }
        false
    }
}
