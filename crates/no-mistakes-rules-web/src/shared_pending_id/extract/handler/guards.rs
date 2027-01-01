//! Guard classification inside handler bodies.

use super::super::super::facts::{ClearKind, HandlerRowGuard, ValueSource};
use super::super::expr::{
    collect_bare_global_locks, eq_operands, is_clear_literal, resolve_source, symbol_of,
    unwrap_expr,
};
use super::HandlerWalker;
use oxc_ast::ast::{Expression, Statement};

impl HandlerWalker<'_> {
    pub(super) fn check_early_return_guard(
        &mut self,
        test: &Expression<'_>,
        consequent: &Statement<'_>,
    ) {
        if !stmt_returns_only(consequent) {
            return;
        }
        let mut locks = Vec::new();
        collect_bare_global_locks(test, self.scope, self.scoping, &mut locks);
        for lock in locks {
            self.record_global_lock(lock);
        }
        let Some((l, r, true)) = eq_operands(test) else {
            return;
        };
        let key_expr = if self.is_local_state(l) {
            r
        } else if self.is_local_state(r) {
            l
        } else {
            return;
        };
        if self.param_path_of(key_expr).is_some() {
            self.row_guards.push(HandlerRowGuard {
                line: self.current_if_line,
            });
        }
    }

    fn is_local_state(&self, expr: &Expression<'_>) -> bool {
        matches!(
            resolve_source(expr, self.scope, self.scoping),
            Some(ValueSource::LocalState(_))
        )
    }

    fn record_global_lock(&mut self, lock: ValueSource) {
        match lock {
            ValueSource::LocalState(id) => self.global_guard_states.push(id),
            ValueSource::TransitionPending(id) => self.global_guard_transitions.push(id),
            ValueSource::GlobalBusyOf(inner) => match *inner {
                ValueSource::LocalState(id) => self.global_guard_states.push(id),
                ValueSource::TransitionPending(id) => self.global_guard_transitions.push(id),
                _ => {}
            },
            _ => {}
        }
    }

    pub(super) fn is_conditional_clear_if(
        &mut self,
        test: &Expression<'_>,
        consequent: &Statement<'_>,
    ) -> bool {
        let Some((l, r, true)) = eq_operands(test) else {
            return false;
        };
        if !is_member_current(l) && !is_member_current(r) {
            return false;
        }
        let target = match consequent {
            Statement::BlockStatement(b) if b.body.len() == 1 => &b.body[0],
            other => other,
        };
        let Some(state_id) = self.clear_call_state_id(target) else {
            return false;
        };
        self.clears.insert(state_id, ClearKind::ConditionalOnOwnId);
        true
    }

    fn clear_call_state_id(&self, stmt: &Statement<'_>) -> Option<usize> {
        let Statement::ExpressionStatement(e) = stmt else {
            return None;
        };
        let Expression::CallExpression(call) = unwrap_expr(&e.expression) else {
            return None;
        };
        let sym = symbol_of(&call.callee, self.scoping)?;
        let &state_id = self.scope.setter_syms.get(&sym)?;
        let first = call.arguments.first()?.as_expression()?;
        is_clear_literal(first).then_some(state_id)
    }
}

fn stmt_returns_only(stmt: &Statement<'_>) -> bool {
    match stmt {
        Statement::ReturnStatement(_) => true,
        Statement::BlockStatement(b) => {
            b.body.len() == 1 && matches!(b.body.last(), Some(Statement::ReturnStatement(_)))
        }
        _ => false,
    }
}

pub(super) fn is_abort_check(expr: &Expression<'_>) -> bool {
    match unwrap_expr(expr) {
        Expression::StaticMemberExpression(m) => m.property.name == "aborted",
        Expression::UnaryExpression(u) => is_abort_check(&u.argument),
        Expression::LogicalExpression(l) => is_abort_check(&l.left) || is_abort_check(&l.right),
        _ => false,
    }
}

fn is_member_current(expr: &Expression<'_>) -> bool {
    matches!(unwrap_expr(expr), Expression::StaticMemberExpression(m) if m.property.name == "current")
}
