use super::imports::map_paginator_symbol;
use super::literals::StaticExpr;
use super::visit::TsCollector;
use crate::facts::DynamoOpKind;
use oxc_ast::ast::{
    AssignmentTarget, Expression, ForStatement, ForStatementLeft, IfStatement, Statement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::{GetSpan, Span};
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
    pub(super) fn invalidate_member_const(&mut self, mut expr: &Expression<'_>) {
        for _ in 0..8 {
            match expr {
                Expression::Identifier(id) => {
                    self.consts.remove(id.name.as_str());
                    return;
                }
                Expression::StaticMemberExpression(m) => expr = &m.object,
                Expression::ComputedMemberExpression(m) => expr = &m.object,
                Expression::ParenthesizedExpression(p) => expr = &p.expression,
                Expression::TSAsExpression(a) => expr = &a.expression,
                Expression::TSSatisfiesExpression(s) => expr = &s.expression,
                Expression::TSNonNullExpression(n) => expr = &n.expression,
                _ => return,
            }
        }
    }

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
        if let Some(shadows) = self.const_shadow_scopes.last_mut() {
            if !shadows.contains_key(&name) {
                shadows.insert(name.clone(), self.consts.get(&name).cloned());
            }
        }
        self.consts.insert(name, value);
    }

    pub(super) fn with_loop_scope(
        &mut self,
        span: Span,
        header: Option<Span>,
        walk_fn: impl FnOnce(&mut Self),
    ) {
        let before = self.snapshot_scopes();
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
        self.join_snapshot(before);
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
        self.join_snapshot(after_init);
        self.pop_client_scope();
        self.pop_command_scope();
        self.pop_const_scope();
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

    pub(super) fn walk_if_branches(&mut self, stmt: &IfStatement<'a>) {
        self.visit_expression(&stmt.test);
        let before = self.snapshot_scopes();
        self.visit_statement(&stmt.consequent);
        if let Some(alt) = &stmt.alternate {
            let after_then = self.swap_snapshot(before);
            self.visit_statement(alt);
            self.join_snapshot(after_then);
        } else {
            self.join_snapshot(before);
        }
    }

    pub(super) fn walk_for_collection(
        &mut self,
        span: Span,
        left: &ForStatementLeft<'a>,
        right: &Expression<'a>,
        body: &Statement<'a>,
    ) {
        self.with_loop_scope(span, Some(right.span()), |this| {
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
