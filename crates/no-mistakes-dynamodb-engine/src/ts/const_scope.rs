use super::imports::map_paginator_symbol;
use super::literals::{capture_static_expr, StaticExpr};
use super::visit::TsCollector;
use crate::facts::DynamoOpKind;
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Expression, ForOfStatement, ForStatementLeft, Statement,
    VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::Span;
use rustc_hash::FxHashMap;

pub(super) fn unwrap_call_start(mut expr: &Expression<'_>) -> Option<u32> {
    for _ in 0..8 {
        match expr {
            Expression::AwaitExpression(a) => expr = &a.argument,
            Expression::ParenthesizedExpression(p) => expr = &p.expression,
            Expression::TSAsExpression(a) => expr = &a.expression,
            Expression::TSSatisfiesExpression(s) => expr = &s.expression,
            Expression::TSNonNullExpression(n) => expr = &n.expression,
            Expression::CallExpression(call) => return Some(call.span.start),
            _ => return None,
        }
    }
    None
}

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
                self.bind_client_var(name.clone(), false);
                self.bind_command_var(name.clone(), Vec::new());
                let val = if self.in_for_left {
                    StaticExpr::Dynamic
                } else {
                    StaticExpr::Undefined
                };
                self.bind_local_const(name, val);
                let prev_var = std::mem::take(&mut self.in_var_decl);
                walk::walk_variable_declarator(self, decl);
                self.in_var_decl = prev_var;
                return;
            };
            let is_client = super::is_client_init(init, &self.imports)
                || matches!(init, Expression::Identifier(rhs) if self.lookup_client_var(rhs.name.as_str()));
            self.bind_client_var(name.clone(), is_client);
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
            self.bind_local_const(name.clone(), captured);
            let prev = self.current_fn.clone();
            if matches!(
                init,
                Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
            ) {
                self.current_fn = Some(name);
            }
            let prev_var = std::mem::take(&mut self.in_var_decl);
            walk::walk_variable_declarator(self, decl);
            self.in_var_decl = prev_var;
            self.current_fn = prev;
            return;
        }
        for id in decl.id.get_binding_identifiers() {
            let name = id.name.as_str();
            self.bind_client_var(name.to_owned(), false);
            self.bind_command_var(name.to_owned(), Vec::new());
            self.bind_local_const(name.to_owned(), StaticExpr::Dynamic);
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

    pub(super) fn match_paginator_call(
        &self,
        call: &oxc_ast::ast::CallExpression<'_>,
    ) -> Option<DynamoOpKind> {
        match &call.callee {
            Expression::Identifier(id) => self.imports.resolve_paginator_name(id.name.as_str()),
            Expression::StaticMemberExpression(m) => {
                let Expression::Identifier(ns) = &m.object else {
                    return None;
                };
                self.imports
                    .namespaces
                    .contains(ns.name.as_str())
                    .then(|| map_paginator_symbol(m.property.name.as_str()))?
            }
            _ => None,
        }
    }
}
