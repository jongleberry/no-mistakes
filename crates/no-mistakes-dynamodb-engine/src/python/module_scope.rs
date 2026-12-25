use super::bindings::{self, Binding, Scope};
use super::blocks::assign_binding;
use super::operations::LoopState;
use super::{paginator, rebound, scope_flow, Walker};
use ruff_python_ast::{Expr, Stmt, StmtClassDef, StmtFunctionDef};
use ruff_text_size::Ranged;

impl Walker<'_> {
    pub(super) fn collect_module_scope(&mut self, body: &[Stmt]) {
        let mut scope = bindings::initial_scope();
        self.stmts(body, &mut scope);
        self.module_scope = scope;
    }

    pub(super) fn resolve_assigned(&mut self, val: &Expr, scope: &mut Scope) -> Option<Binding> {
        if let Some((kind, pcall)) = paginator::paginate_call(val, scope) {
            let capped = paginator::is_max_items_capped(pcall);
            let op_idx = if self.collect_only {
                self.handled_paginates
                    .get(&pcall.start().to_u32())
                    .copied()
                    .flatten()
            } else {
                self.record_paginate(pcall, kind, scope, !capped)
            };
            self.eval_expr(val, scope, false);
            return (!capped)
                .then_some(op_idx)
                .flatten()
                .map(Binding::PageIterator);
        }
        let bound = bindings::resolve_expr(val, scope);
        self.eval_expr(val, scope, false);
        bound
    }

    pub(super) fn eval_expr(&mut self, expr: &Expr, scope: &mut Scope, conditional: bool) {
        if self.collect_only {
            scope_flow::apply_walrus(expr, scope, conditional, bindings::resolve_expr);
        } else {
            super::exprs::inspect_expr(self, expr, scope, conditional);
        }
    }

    pub(super) fn eval_target(&mut self, target: &Expr, scope: &mut Scope, conditional: bool) {
        let mut subexprs = Vec::new();
        scope_flow::visit_target_subexprs(target, &mut |e| subexprs.push(e));
        for expr in subexprs {
            self.eval_expr(expr, scope, conditional);
        }
    }

    pub(super) fn visit_binding_stmt(&mut self, stmt: &Stmt, scope: &mut Scope) {
        match stmt {
            Stmt::Assign(node) => {
                let bound = self.resolve_assigned(&node.value, scope);
                let mut nones = Vec::new();
                for target in &node.targets {
                    rebound::unpacked_nones(target, &node.value, scope, &mut nones);
                }
                for target in &node.targets {
                    self.eval_target(target, scope, false);
                    let bound = rebound::unless_rebound(target, bound.clone(), &self.rebound);
                    assign_binding(target, bound, scope);
                }
                for name in nones {
                    let bound = Some(Binding::NoneValue);
                    let bound = rebound::unless_rebound(name, bound, &self.rebound);
                    assign_binding(name, bound, scope);
                }
            }
            Stmt::AnnAssign(node) => {
                let bound = node
                    .value
                    .as_ref()
                    .and_then(|val| self.resolve_assigned(val, scope));
                self.eval_target(&node.target, scope, false);
                let bound = rebound::unless_rebound(&node.target, bound, &self.rebound);
                assign_binding(&node.target, bound, scope);
            }
            Stmt::AugAssign(node) => {
                self.eval_expr(&node.value, scope, false);
                self.eval_target(&node.target, scope, false);
                bindings::hide_target(&node.target, scope);
            }
            Stmt::Delete(node) => {
                for target in &node.targets {
                    self.eval_target(target, scope, false);
                    bindings::hide_target(target, scope);
                }
            }
            _ => {}
        }
    }

    pub(super) fn visit_function(&mut self, node: &StmtFunctionDef, scope: &mut Scope) {
        for decorator in &node.decorator_list {
            self.eval_expr(&decorator.expression, scope, false);
        }
        for default in node
            .parameters
            .iter_non_variadic_params()
            .filter_map(|p| p.default.as_deref())
        {
            self.eval_expr(default, scope, false);
        }
        if !self.collect_only {
            let mut inner = if self.in_function {
                let mut inner = scope.clone();
                rebound::forget_nones_written_later(&mut inner, &self.last_writes, node.start());
                inner
            } else {
                self.module_scope.clone()
            };
            bindings::bind_params(&node.parameters, &mut inner, Binding::Local);
            let prev_fn = self.in_function;
            let (prev_loop, prev_try) =
                (self.loop_exits.take(), std::mem::take(&mut self.try_states));
            self.in_function = true;
            let outer = std::mem::replace(&mut self.rebound, rebound::in_function(node));
            let writes = rebound::last_writes(&node.body);
            let outer_writes = std::mem::replace(&mut self.last_writes, writes);
            self.in_loop(LoopState::None, |w| w.scope_body(&node.body, &mut inner));
            (self.rebound, self.last_writes) = (outer, outer_writes);
            (self.loop_exits, self.try_states) = (prev_loop, prev_try);
            self.in_function = prev_fn;
        }
        scope.remove(node.name.as_str());
    }

    pub(super) fn visit_class(&mut self, node: &StmtClassDef, scope: &mut Scope) {
        for decorator in &node.decorator_list {
            self.eval_expr(&decorator.expression, scope, false);
        }
        if let Some(args) = &node.arguments {
            for arg in &args.args {
                self.eval_expr(arg, scope, false);
            }
            for kw in &args.keywords {
                self.eval_expr(&kw.value, scope, false);
            }
        }
        if !self.collect_only {
            let mut inner = scope.clone();
            let (prev_loop, prev_try) =
                (self.loop_exits.take(), std::mem::take(&mut self.try_states));
            let outer = std::mem::replace(&mut self.rebound, rebound::in_class(&node.body));
            self.in_loop(LoopState::None, |w| w.scope_body(&node.body, &mut inner));
            self.rebound = outer;
            (self.loop_exits, self.try_states) = (prev_loop, prev_try);
        }
        scope.remove(node.name.as_str());
    }
}
