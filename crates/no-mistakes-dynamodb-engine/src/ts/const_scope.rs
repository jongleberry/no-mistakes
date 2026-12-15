use super::literals::StaticExpr;
use super::visit::TsCollector;
use oxc_ast::ast::{AssignmentTarget, Expression, ForStatementLeft, IfStatement, Statement};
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
        self.loop_depth += 1;
        let prev_hdr = self.loop_header;
        self.loop_header = header;
        self.push_const_scope();
        self.push_command_scope();
        self.scope_stack.push(span);
        walk_fn(self);
        self.scope_stack.pop();
        self.pop_command_scope();
        self.pop_const_scope();
        self.loop_depth -= 1;
        self.loop_header = prev_hdr;
    }

    pub(super) fn walk_for_left(&mut self, left: &ForStatementLeft<'a>) {
        if let Some(AssignmentTarget::AssignmentTargetIdentifier(id)) = left.as_assignment_target()
        {
            let name = id.name.as_str();
            self.consts.remove(name);
            self.invalidate_outer_command_var(name);
        }
        let prev = self.in_for_left;
        self.in_for_left = true;
        walk::walk_for_statement_left(self, left);
        self.in_for_left = prev;
    }

    pub(super) fn walk_if_branches(&mut self, stmt: &IfStatement<'a>) {
        self.visit_expression(&stmt.test);
        let before = self.consts.clone();
        self.visit_statement(&stmt.consequent);
        if let Some(alt) = &stmt.alternate {
            let after_then = std::mem::replace(&mut self.consts, before);
            self.visit_statement(alt);
            self.consts.retain(|k, v| after_then.get(k) == Some(v));
        } else {
            self.consts.retain(|k, v| before.get(k) == Some(v));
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
}
