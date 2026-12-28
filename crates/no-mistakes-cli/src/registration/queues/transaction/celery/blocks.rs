use super::bindings::{self as b, Scope};
use super::consumers::Consumption;
use super::scope::{self, TxState};
use super::walk::Walker;
use no_mistakes_dynamodb_engine::python::scope_flow::Flow;
use no_mistakes_dynamodb_engine::python::scope_flow::{
    apply_walrus, hide_target, is_non_empty_iter, loop_else_entry, visit_target_subexprs,
    Exceptions, LoopExits,
};
use ruff_python_ast::{Expr, Stmt, StmtFor, StmtWhile, StmtWith};

impl Walker<'_, '_> {
    fn iteration(&mut self, expr: &Expr, scope: &Scope, in_tx: TxState, mode: Consumption) {
        if !self.collect_only {
            if let Some((in_tx, out)) = self.effects.destination(in_tx) {
                super::calls::CallFinder {
                    source: self.source,
                    targets: self.targets,
                    scope,
                    in_tx,
                    out,
                }
                .consume(expr, mode);
            }
        }
    }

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
                let bound = assignment_value(&node.value, scope);
                if node
                    .targets
                    .iter()
                    .any(|target| matches!(target, Expr::Tuple(_) | Expr::List(_)))
                {
                    self.iteration(&node.value, scope, in_tx, Consumption::Partial);
                    super::reads::advance(&node.value, scope, true);
                }
                self.eval_expr(&node.value, scope, in_tx, false);
                for target in &node.targets {
                    self.eval_target(target, scope, in_tx, false);
                    scope::assign(target, bound.clone(), scope);
                }
            }
            Stmt::AnnAssign(node) => {
                let bound = node.value.as_ref().and_then(|val| {
                    let b = assignment_value(val, scope);
                    self.eval_expr(val, scope, in_tx, false);
                    b
                });
                self.eval_target(&node.target, scope, in_tx, false);
                scope::assign(&node.target, bound, scope);
            }
            Stmt::AugAssign(node) => {
                // An overloaded update such as += can iterate its operand.
                self.iteration(&node.value, scope, in_tx, Consumption::Unknown);
                super::reads::advance(&node.value, scope, false);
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

    pub(super) fn visit_with(
        &mut self,
        node: &StmtWith,
        scope: &mut Scope,
        in_tx: TxState,
    ) -> bool {
        let mut enters_tx = in_tx;
        for item in &node.items {
            let tx = b::tx_boundary_state(&item.context_expr, scope, self.targets);
            self.eval_expr(&item.context_expr, scope, enters_tx, false);
            enters_tx = enters_tx.enter(tx);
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
        self.with_body(&node.body, scope, body_tx)
    }

    pub(super) fn visit_for(&mut self, node: &StmtFor, scope: &mut Scope, in_tx: TxState) -> bool {
        let mode = super::consumers::loop_mode(&node.body);
        self.iteration(&node.iter, scope, in_tx, mode);
        self.eval_expr(&node.iter, scope, in_tx, false);
        // The body can read the same iterator before the loop finishes.
        super::reads::advance(&node.iter, scope, false);
        let non_empty = is_non_empty_iter(&node.iter);
        self.eval_target(&node.target, scope, in_tx, !non_empty);
        let mut target_scope = scope.clone();
        hide_target(&node.target, &mut target_scope);
        let mut body_scope = target_scope.clone();
        let prev_exits = self.loop_exits.replace(LoopExits::default());
        let live = self.stmts(&node.body, &mut body_scope, in_tx);
        let exits = self.loop_exits.take().unwrap_or_default();
        self.loop_exits = prev_exits;
        let normal = loop_else_entry(scope, live.then_some(body_scope), &exits, non_empty);
        self.finish_loop(scope, normal, exits, &node.orelse, in_tx)
    }

    pub(super) fn visit_while(
        &mut self,
        node: &StmtWhile,
        scope: &mut Scope,
        in_tx: TxState,
    ) -> bool {
        self.eval_expr(&node.test, scope, in_tx, false);
        let mut body_scope = scope.clone();
        let prev_exits = self.loop_exits.replace(LoopExits::default());
        let live = self.stmts(&node.body, &mut body_scope, in_tx);
        let exits = self.loop_exits.take().unwrap_or_default();
        self.loop_exits = prev_exits;
        self.finish_while(node, scope, live.then_some(body_scope), exits, in_tx)
    }
}

impl Flow<b::Binding, TxState> for Walker<'_, '_> {
    fn block(&mut self, body: &[ruff_python_ast::Stmt], scope: &mut Scope, in_tx: TxState) -> bool {
        self.stmts(body, scope, in_tx)
    }
    fn test(&mut self, expr: &Expr, scope: &mut Scope, in_tx: TxState) {
        self.eval_expr(expr, scope, in_tx, false);
    }
    fn guard_effect(&self, expr: &Expr, scope: &mut Scope) {
        apply_walrus(expr, scope, true, b::resolve_expr);
    }
    fn exceptions(&mut self) -> &mut Exceptions<b::Binding> {
        &mut self.try_states
    }
    fn loops(&mut self) -> &mut Option<LoopExits<b::Binding>> {
        &mut self.loop_exits
    }
    fn collecting(&mut self) -> &mut bool {
        &mut self.collect_only
    }
}

// Keep positive proof only for values whose iteration creates a fresh
// cursor. A shadowed range can return an arbitrary iterator.
fn assignment_value(value: &Expr, scope: &Scope) -> Option<b::Binding> {
    match value {
        Expr::List(_) | Expr::Tuple(_) | Expr::Set(_) | Expr::Dict(_) | Expr::StringLiteral(_) => {
            Some(b::Binding::Reiterable)
        }
        Expr::Call(c) if matches!(c.func.as_ref(), Expr::Name(n) if n.id.as_str() == "range" && !scope.contains_key("range")) => {
            Some(b::Binding::Reiterable)
        }
        _ => b::resolve_expr(value, scope),
    }
}
