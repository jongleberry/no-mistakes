use super::bindings::{self, Scope};
use super::blocks::assign_binding;
use super::operations::LoopState;
use super::{assigns, scope_flow, Walker};
use ruff_python_ast::{Expr, Stmt, StmtClassDef, StmtFunctionDef};
use std::collections::HashSet;

pub(super) fn collect_module_scope(body: &[Stmt]) -> Scope {
    let mut scope = Scope::new();
    apply_stmts(body, &mut scope);
    scope
}

impl Walker<'_> {
    pub(super) fn eval_expr(&mut self, expr: &Expr, scope: &mut Scope, conditional: bool) {
        self.expr(expr, scope);
        scope_flow::apply_walrus(expr, scope, conditional, bindings::uncertain_binding);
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
                for target in &node.targets {
                    self.eval_target(target, scope, false);
                    assign_binding(target, bound.clone(), scope);
                }
            }
            Stmt::AnnAssign(node) => {
                let bound = node
                    .value
                    .as_ref()
                    .and_then(|val| self.resolve_assigned(val, scope));
                self.eval_target(&node.target, scope, false);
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
        let mut inner = if self.in_function {
            scope.clone()
        } else {
            self.module_scope.clone()
        };
        bindings::hide_params(&node.parameters, &mut inner);
        let prev_fn = self.in_function;
        self.in_function = true;
        self.in_loop(LoopState::None, |w| w.stmts(&node.body, &mut inner));
        self.in_function = prev_fn;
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
        let mut inner = scope.clone();
        self.in_loop(LoopState::None, |w| w.stmts(&node.body, &mut inner));
        scope.remove(node.name.as_str());
    }
}

fn apply_stmts(body: &[Stmt], scope: &mut Scope) {
    let unc = bindings::uncertain_binding;
    for stmt in body {
        match stmt {
            Stmt::Import(n) => bindings::apply_import(n, scope),
            Stmt::ImportFrom(n) => bindings::apply_import_from(n, scope),
            Stmt::Assign(n) => {
                let bound = bindings::resolve_expr(&n.value, scope);
                scope_flow::apply_walrus(&n.value, scope, false, unc);
                n.targets
                    .iter()
                    .for_each(|t| assign_binding(t, bound.clone(), scope));
            }
            Stmt::AnnAssign(n) => {
                let bound = n.value.as_ref().and_then(|v| {
                    let b = bindings::resolve_expr(v, scope);
                    scope_flow::apply_walrus(v, scope, false, unc);
                    b
                });
                assign_binding(&n.target, bound, scope);
            }
            Stmt::AugAssign(n) => {
                scope_flow::apply_walrus(&n.value, scope, false, unc);
                bindings::hide_target(&n.target, scope);
            }
            Stmt::Delete(n) => n
                .targets
                .iter()
                .for_each(|t| bindings::hide_target(t, scope)),
            Stmt::TypeAlias(n) => scope_flow::hide_target(&n.name, scope),
            Stmt::FunctionDef(n) => {
                scope.remove(n.name.as_str());
            }
            Stmt::ClassDef(n) => {
                scope.remove(n.name.as_str());
            }
            Stmt::With(n) => {
                for item in &n.items {
                    let bound = item
                        .optional_vars
                        .as_ref()
                        .and_then(|_| bindings::resolve_expr(&item.context_expr, scope));
                    scope_flow::apply_walrus(&item.context_expr, scope, false, unc);
                    if let Some(var) = &item.optional_vars {
                        assign_binding(var, bound, scope);
                    }
                }
                apply_stmts(&n.body, scope);
            }
            Stmt::If(_) | Stmt::For(_) | Stmt::While(_) | Stmt::Try(_) | Stmt::Match(_) => {
                let mut assigned = HashSet::new();
                assigns::collect_assigned(std::slice::from_ref(stmt), &mut assigned);
                for name in assigned {
                    match scope.get(&name).and_then(unc) {
                        Some(u) => {
                            scope.insert(name, u);
                        }
                        None => {
                            scope.remove(&name);
                        }
                    }
                }
            }
            Stmt::Expr(n) => scope_flow::apply_walrus(&n.value, scope, false, unc),
            Stmt::Assert(n) => {
                scope_flow::apply_walrus(&n.test, scope, false, unc);
                if let Some(msg) = &n.msg {
                    scope_flow::apply_walrus(msg, scope, true, unc);
                }
            }
            Stmt::Raise(n) => {
                for expr in [n.exc.as_deref(), n.cause.as_deref()].into_iter().flatten() {
                    scope_flow::apply_walrus(expr, scope, false, unc);
                }
            }
            Stmt::Return(n) => {
                if let Some(v) = &n.value {
                    scope_flow::apply_walrus(v, scope, false, unc);
                }
            }
            Stmt::Global(_)
            | Stmt::Nonlocal(_)
            | Stmt::Pass(_)
            | Stmt::Break(_)
            | Stmt::Continue(_)
            | Stmt::IpyEscapeCommand(_) => {}
        }
    }
}
