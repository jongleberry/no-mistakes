use super::bindings::{self as b, Scope};
use super::scope::{self, TxState};
use super::walk::Walker;
use no_mistakes_dynamodb_engine::python::scope_flow::{
    apply_walrus, finish_loop, hide_pattern, hide_target, is_irrefutable_pattern,
    is_non_empty_iter, loop_else_entry, merge_scopes, record_if_active, visit_target_subexprs,
    LoopExits,
};
use ruff_python_ast::{
    ExceptHandler, Expr, Stmt, StmtFor, StmtIf, StmtMatch, StmtTry, StmtWhile, StmtWith,
};

impl Walker<'_, '_> {
    fn eval_target(&mut self, target: &Expr, scope: &mut Scope, in_tx: TxState, cond: bool) {
        let mut subexprs = Vec::new();
        visit_target_subexprs(target, &mut |e| subexprs.push(e));
        for expr in subexprs {
            self.eval_expr(expr, scope, in_tx, cond);
        }
    }

    pub(super) fn visit_binding_stmt(&mut self, stmt: &Stmt, scope: &mut Scope, in_tx: TxState) {
        match stmt {
            Stmt::Assign(node) => {
                let bound = b::resolve_expr(&node.value, scope);
                self.eval_expr(&node.value, scope, in_tx, false);
                for target in &node.targets {
                    self.eval_target(target, scope, in_tx, false);
                    scope::assign(target, bound.clone(), scope);
                }
            }
            Stmt::AnnAssign(node) => {
                let bound = node.value.as_ref().and_then(|val| {
                    let b = b::resolve_expr(val, scope);
                    self.eval_expr(val, scope, in_tx, false);
                    b
                });
                self.eval_target(&node.target, scope, in_tx, false);
                scope::assign(&node.target, bound, scope);
            }
            Stmt::AugAssign(node) => {
                self.eval_expr(&node.value, scope, in_tx, false);
                self.eval_target(&node.target, scope, in_tx, false);
                hide_target(&node.target, scope);
            }
            Stmt::Delete(node) => {
                for target in &node.targets {
                    self.eval_target(target, scope, in_tx, false);
                    hide_target(target, scope);
                }
            }
            _ => {}
        }
    }

    pub(super) fn visit_with(&mut self, node: &StmtWith, scope: &mut Scope, in_tx: TxState) {
        let mut enters_tx = in_tx;
        for item in &node.items {
            if enters_tx.is_active() {
                self.expr(&item.context_expr, scope, enters_tx);
            }
            let tx = b::tx_boundary_state(&item.context_expr, scope, self.targets);
            enters_tx = enters_tx.enter(tx);
            apply_walrus(&item.context_expr, scope, false, b::resolve_expr);
            if let Some(var) = &item.optional_vars {
                self.eval_target(var, scope, enters_tx, false);
                hide_target(var, scope);
            }
        }
        let body_tx = if self.collect_only {
            TxState::None
        } else {
            enters_tx
        };
        self.stmts(&node.body, scope, body_tx);
    }

    pub(super) fn visit_if(&mut self, node: &StmtIf, scope: &mut Scope, in_tx: TxState) {
        self.eval_expr(&node.test, scope, in_tx, false);
        let mut then_scope = scope.clone();
        self.stmts(&node.body, &mut then_scope, in_tx);
        let mut paths = vec![then_scope];
        let mut fallthrough = scope.clone();
        let mut has_else = false;
        for clause in &node.elif_else_clauses {
            if let Some(test) = &clause.test {
                self.eval_expr(test, &mut fallthrough, in_tx, false);
                let mut branch = fallthrough.clone();
                self.stmts(&clause.body, &mut branch, in_tx);
                paths.push(branch);
            } else {
                self.stmts(&clause.body, &mut fallthrough, in_tx);
                paths.push(fallthrough.clone());
                has_else = true;
            }
        }
        if !has_else {
            paths.push(fallthrough);
        }
        *scope = merge_scopes(&paths);
    }

    pub(super) fn visit_try(&mut self, node: &StmtTry, scope: &mut Scope, in_tx: TxState) {
        let mut body_scope = scope.clone();
        let prev_try = self.try_states.replace(scope.clone());
        self.stmts(&node.body, &mut body_scope, in_tx);
        let mut except_entry = self.try_states.take().unwrap_or_else(|| body_scope.clone());
        if except_entry != body_scope {
            except_entry = merge_scopes(&[except_entry, body_scope.clone()]);
        }
        self.try_states = prev_try;
        record_if_active(&mut self.try_states, &except_entry);
        let mut normal_scope = body_scope;
        self.stmts(&node.orelse, &mut normal_scope, in_tx);
        let mut paths = vec![normal_scope];
        for handler in &node.handlers {
            let ExceptHandler::ExceptHandler(h) = handler;
            let mut inner = except_entry.clone();
            if let Some(ty) = &h.type_ {
                self.eval_expr(ty, &mut inner, in_tx, false);
            }
            if let Some(name) = &h.name {
                inner.remove(name.as_str());
            }
            self.stmts(&h.body, &mut inner, in_tx);
            if let Some(name) = &h.name {
                inner.remove(name.as_str());
            }
            paths.push(inner);
        }
        let mut post_try = merge_scopes(&paths);
        self.stmts(&node.finalbody, &mut post_try, in_tx);
        *scope = post_try;
    }

    pub(super) fn visit_match(&mut self, node: &StmtMatch, scope: &mut Scope, in_tx: TxState) {
        self.eval_expr(&node.subject, scope, in_tx, false);
        let mut paths = Vec::new();
        let mut exhaustive = false;
        for case in &node.cases {
            let mut case_scope = scope.clone();
            hide_pattern(&case.pattern, &mut case_scope);
            if let Some(guard) = &case.guard {
                if in_tx.is_active() {
                    self.expr(guard, &case_scope, in_tx);
                }
                apply_walrus(guard, &mut case_scope, false, b::resolve_expr);
                apply_walrus(guard, scope, true, b::resolve_expr);
            }
            self.stmts(&case.body, &mut case_scope, in_tx);
            paths.push(case_scope);
            if case.guard.is_none() && is_irrefutable_pattern(&case.pattern) {
                exhaustive = true;
            }
        }
        if !exhaustive {
            paths.push(scope.clone());
        }
        *scope = merge_scopes(&paths);
    }

    pub(super) fn visit_for(&mut self, node: &StmtFor, scope: &mut Scope, in_tx: TxState) {
        self.eval_expr(&node.iter, scope, in_tx, false);
        let non_empty = is_non_empty_iter(&node.iter);
        self.eval_target(&node.target, scope, in_tx, !non_empty);
        let mut target_scope = scope.clone();
        hide_target(&node.target, &mut target_scope);
        let mut body_scope = target_scope.clone();
        let prev_exits = self.loop_exits.replace(LoopExits::default());
        self.stmts(&node.body, &mut body_scope, in_tx);
        let exits = self.loop_exits.take().unwrap_or_default();
        self.loop_exits = prev_exits;
        let has_else = !node.orelse.is_empty();
        let mut normal_end = loop_else_entry(scope, &body_scope, &exits, non_empty);
        if has_else {
            self.stmts(&node.orelse, &mut normal_end, in_tx);
        }
        *scope = finish_loop(normal_end, body_scope, exits, has_else);
    }

    pub(super) fn visit_while(&mut self, node: &StmtWhile, scope: &mut Scope, in_tx: TxState) {
        self.eval_expr(&node.test, scope, in_tx, false);
        let mut body_scope = scope.clone();
        let prev_exits = self.loop_exits.replace(LoopExits::default());
        self.stmts(&node.body, &mut body_scope, in_tx);
        let exits = self.loop_exits.take().unwrap_or_default();
        self.loop_exits = prev_exits;
        let has_else = !node.orelse.is_empty();
        let mut normal_end = loop_else_entry(scope, &body_scope, &exits, false);
        if has_else {
            self.stmts(&node.orelse, &mut normal_end, in_tx);
        }
        *scope = finish_loop(normal_end, body_scope, exits, has_else);
    }
}
