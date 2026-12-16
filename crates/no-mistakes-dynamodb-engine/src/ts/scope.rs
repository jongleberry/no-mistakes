use super::literals::{capture_static_expr, StaticExpr};
use super::visit::TsCollector;
use crate::facts::DynamoOpKind;
use oxc_ast::ast::{AssignmentExpression, AssignmentTarget, Expression, FormalParameters};
use oxc_ast_visit::Visit;
use rustc_hash::FxHashMap;

pub(super) type CommandAlternative = (DynamoOpKind, Option<StaticExpr>);
pub(super) type CommandVarEntry = Vec<CommandAlternative>;

impl<'a> TsCollector<'a> {
    pub(super) fn push_command_scope(&mut self) {
        self.command_var_scopes.push(FxHashMap::default());
    }

    pub(super) fn pop_command_scope(&mut self) {
        self.command_var_scopes.pop();
    }

    pub(super) fn bind_command_var(&mut self, name: String, entry: CommandVarEntry) {
        let scope = if self.in_var_decl {
            let idx = self.fn_scope_depths.last().map_or(0, |d| d.1);
            self.command_var_scopes.get_mut(idx)
        } else {
            self.command_var_scopes.last_mut()
        };
        if let Some(scope) = scope {
            scope.insert(name, entry);
        }
    }

    pub(super) fn assign_command_var(&mut self, name: &str, entry: CommandVarEntry) {
        for scope in self.command_var_scopes.iter_mut().rev() {
            if let Some(slot) = scope.get_mut(name) {
                *slot = entry;
                return;
            }
        }
        self.bind_command_var(name.to_owned(), entry);
    }

    pub(super) fn invalidate_outer_command_var(&mut self, name: &str) {
        for scope in self.command_var_scopes.iter_mut().rev() {
            if let Some(slot) = scope.get_mut(name) {
                slot.clear();
                break;
            }
        }
    }

    pub(super) fn lookup_command_var(&self, name: &str) -> CommandVarEntry {
        for scope in self.command_var_scopes.iter().rev() {
            if let Some(entry) = scope.get(name) {
                return entry.clone();
            }
        }
        Vec::new()
    }

    fn eval_command_binding(&self, init: &Expression<'_>) -> CommandVarEntry {
        self.match_command_new(init)
            .map(|(op, input)| vec![(op, input.map(|e| capture_static_expr(e, &self.consts)))])
            .unwrap_or_else(|| {
                self.command_candidate(init)
                    .then_some((DynamoOpKind::Unknown, None))
                    .into_iter()
                    .collect()
            })
    }

    pub(super) fn record_command_binding(&mut self, name: &str, init: &Expression<'_>) {
        let entry = self.eval_command_binding(init);
        self.bind_command_var(name.to_owned(), entry);
    }

    pub(super) fn record_assignment_binding(&mut self, assign: &AssignmentExpression<'_>) {
        match &assign.left {
            AssignmentTarget::AssignmentTargetIdentifier(id) => {
                let name = id.name.as_str();
                self.consts.remove(name);
                let entry = self.eval_command_binding(&assign.right);
                self.assign_command_var(name, entry);
                let is_client = super::is_client_init(&assign.right, &self.imports)
                    || matches!(&assign.right, Expression::Identifier(rhs) if self.lookup_client_var(rhs.name.as_str()));
                self.assign_client_var(name, is_client);
            }
            AssignmentTarget::StaticMemberExpression(m) => {
                self.invalidate_member_target(
                    &m.object,
                    Some(m.property.name.as_str().to_owned()),
                    false,
                );
            }
            AssignmentTarget::ComputedMemberExpression(m) => {
                let prop = super::member_mut::computed_prop_name(&m.expression);
                self.invalidate_member_target(&m.object, prop, false);
            }
            _ => {}
        }
    }

    pub(super) fn with_function_scope(
        &mut self,
        params: &FormalParameters<'a>,
        propagate: bool,
        walk_fn: impl FnOnce(&mut Self),
    ) {
        self.with_fn_scope_inner(propagate, |this| {
            let patterns = params
                .items
                .iter()
                .map(|param| &param.pattern)
                .chain(params.rest.iter().map(|rest| &rest.rest.argument));
            for id in patterns.flat_map(|pattern| pattern.get_binding_identifiers()) {
                let name = id.name.as_str().to_owned();
                this.bind_local_const(name.clone(), StaticExpr::Dynamic);
                this.bind_command_var(name.clone(), Vec::new());
                this.bind_client_var(name, false);
            }
            walk_fn(this);
        });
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
        if let Expression::CallExpression(call) = &stmt.right {
            if let Some(op) = self.match_paginator_call(call) {
                let span = call.span;
                let arg = call.arguments.get(1).and_then(|a| a.as_expression());
                self.for_await_paginator = true;
                self.with_loop_scope(stmt.span, false, |this| {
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
                self.with_loop_scope(stmt.span, false, |this| {
                    this.record_captured_op(call_span, op, captured.clone(), None);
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
