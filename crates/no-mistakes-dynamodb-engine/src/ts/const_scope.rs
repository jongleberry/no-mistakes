use super::imports::map_paginator_symbol;
use super::literals::{capture_static_expr, ObjectEntry, StaticExpr};
use super::visit::TsCollector;
use crate::facts::DynamoOpKind;
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Expression, ForOfStatement, ForStatementLeft, Statement,
    VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::Span;
use rustc_hash::FxHashMap;

include!("const_scope_helpers.rs");

impl<'a> TsCollector<'a> {
    pub(super) fn push_const_scope(&mut self) {
        self.const_shadow_scopes.push(FxHashMap::default());
    }

    pub(super) fn pop_const_scope(&mut self) {
        if let Some(shadows) = self.const_shadow_scopes.pop() {
            for (name, prev) in shadows {
                if let Some(val) = prev {
                    self.consts.insert(name, val);
                } else {
                    self.consts.remove(&name);
                }
            }
        }
    }

    pub(super) fn bind_local_const(&mut self, name: String, value: StaticExpr) {
        if self.in_var_decl {
            let fn_const_depth = self.fn_scope_depths.last().map_or(0, |d| d.0);
            if fn_const_depth > 0 {
                if let Some(shadows) = self.const_shadow_scopes.get_mut(fn_const_depth - 1) {
                    if !shadows.contains_key(&name) {
                        shadows.insert(name.clone(), self.consts.get(&name).cloned());
                    }
                }
            }
            for shadows in &mut self.const_shadow_scopes[fn_const_depth..] {
                shadows.remove(&name);
            }
            self.consts.insert(name, value);
            return;
        }
        if let Some(shadows) = self.const_shadow_scopes.last_mut() {
            if !shadows.contains_key(&name) {
                shadows.insert(name.clone(), self.consts.get(&name).cloned());
            }
        }
        self.consts.insert(name, value);
    }

    pub(super) fn walk_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if let BindingPattern::BindingIdentifier(id) = &decl.id {
            let name = id.name.as_str().to_owned();
            let Some(init) = &decl.init else {
                let bid = self.local_clients.binding_id(id.span.start);
                let slot = self
                    .local_clients
                    .resolved_client_slot(bid)
                    .unwrap_or_else(|| {
                        super::local_clients::ClientSlot::unrelated().with_binding(bid)
                    });
                self.bind_client_var(name.clone(), slot);
                self.bind_command_var(name.clone(), Vec::new());
                let value = if self.in_for_left {
                    StaticExpr::Dynamic
                } else {
                    declared_value(&self.local_clients, bid, StaticExpr::Undefined)
                };
                self.bind_local_const(name, value);
                let prev_var = std::mem::take(&mut self.in_var_decl);
                walk::walk_variable_declarator(self, decl);
                self.in_var_decl = prev_var;
                return;
            };
            let bid = self.local_clients.binding_id(id.span.start);
            let mut slot = self.eval_client_expr_for_binding(init, id.span.start);
            if slot.state == super::local_clients::ClientValue::Unrelated {
                if let Some(typed) = self.local_clients.resolved_client_slot(bid) {
                    slot = typed;
                }
            }
            self.bind_client_var(name.clone(), slot);
            if let Expression::CallExpression(call) = init {
                if let Some(op) = self.match_paginator_call(call) {
                    self.bind_command_var(name.clone(), Vec::new());
                    let captured = call
                        .arguments
                        .get(1)
                        .and_then(|a| a.as_expression())
                        .map(|e| capture_static_expr(e, &self.consts));
                    let previous = std::mem::take(&mut self.in_var_decl);
                    self.walk_nested_call_args(call);
                    self.in_var_decl = previous;
                    self.insert_local_paginator(name, (op, call.span, captured));
                    return;
                }
            }
            self.record_command_binding(&name, init);
            let captured = capture_static_expr(init, &self.consts);
            let value = declared_value(&self.local_clients, bid, captured);
            self.bind_local_const(name.clone(), value);
            let prev = self.current_fn.clone();
            if matches!(
                init,
                Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
            ) {
                self.current_fn = Some((name, bid));
            }
            let prev_var = std::mem::take(&mut self.in_var_decl);
            walk::walk_variable_declarator(self, decl);
            self.in_var_decl = prev_var;
            self.current_fn = prev;
            return;
        }
        for id in decl.id.get_binding_identifiers() {
            let name = id.name.as_str();
            let bid = self.local_clients.binding_id(id.span.start);
            let slot = self
                .local_clients
                .resolved_client_slot(bid)
                .unwrap_or_else(|| super::local_clients::ClientSlot::unrelated().with_binding(bid));
            self.bind_client_var(name.to_owned(), slot);
            self.bind_command_var(name.to_owned(), Vec::new());
            self.bind_local_const(name.to_owned(), StaticExpr::Dynamic);
        }
        if let Some(init) = &decl.init {
            self.bind_destructure_client_vars(&decl.id, init);
        }
        let prev_var = std::mem::take(&mut self.in_var_decl);
        walk::walk_variable_declarator(self, decl);
        self.in_var_decl = prev_var;
    }

    pub(super) fn walk_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        let prev_pag = self.for_await_paginator;
        if stmt.r#await && self.visit_for_await_paginator(stmt) {
            self.for_await_paginator = prev_pag;
            return;
        }
        self.walk_for_collection(stmt.span, &stmt.left, &stmt.right, &stmt.body);
    }

    pub(super) fn walk_for_left(&mut self, left: &ForStatementLeft<'a>) {
        if let Some(AssignmentTarget::AssignmentTargetIdentifier(id)) = left.as_assignment_target()
        {
            let name = id.name.as_str();
            self.consts.remove(name);
            self.invalidate_outer_command_var(name);
            self.invalidate_outer_client_var(name);
        }
        let prev = self.in_for_left;
        self.in_for_left = true;
        walk::walk_for_statement_left(self, left);
        self.in_for_left = prev;
    }

    pub(super) fn walk_for_collection(
        &mut self,
        span: Span,
        left: &ForStatementLeft<'a>,
        right: &Expression<'a>,
        body: &Statement<'a>,
    ) {
        self.with_loop_scope(span, false, |this| {
            this.visit_expression(right);
            this.walk_for_left(left);
            this.visit_statement(body);
        });
    }

    pub(super) fn walk_nested_call_args(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        let prev = self.direct_return_call_start.take();
        if let Expression::StaticMemberExpression(member) = &call.callee {
            if !matches!(&member.object, Expression::Identifier(_)) {
                self.visit_expression(&member.object);
            }
        }
        for arg in &call.arguments {
            self.visit_argument(arg);
        }
        self.direct_return_call_start = prev;
    }
}
