use super::bindings::{self as b, Binding, Scope};
use no_mistakes_dynamodb_engine::python::assigns::collect_assigned;
use no_mistakes_dynamodb_engine::python::scope_flow::{apply_walrus, hide_target};
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::options::Targets;
use ruff_python_ast::{Expr, Stmt};
use std::collections::HashSet;

pub(super) fn uncertain_binding(binding: &Binding) -> Option<Binding> {
    match binding {
        Binding::CeleryApp
        | Binding::Task(_)
        | Binding::Module(_)
        | Binding::External
        | Binding::ExternalSharedTask
        | Binding::Uncertain
        | Binding::SharedTask => Some(Binding::Uncertain),
        Binding::CeleryModule | Binding::CeleryCls | Binding::TxBoundary => None,
    }
}

pub(super) fn assign(target: &Expr, bound: Option<Binding>, scope: &mut Scope) {
    match (target, bound) {
        (Expr::Name(name), Some(binding)) => {
            scope.insert(name.id.to_string(), binding);
        }
        _ => hide_target(target, scope),
    }
}

pub(super) fn apply_binding(stmt: &Stmt, scope: &mut Scope) {
    match stmt {
        Stmt::Assign(node) => {
            let bound = b::resolve_expr(&node.value, scope);
            apply_walrus(&node.value, scope, false, uncertain_binding);
            node.targets
                .iter()
                .for_each(|t| assign(t, bound.clone(), scope));
        }
        Stmt::AnnAssign(node) => {
            let bound = node.value.as_ref().and_then(|v| {
                let resolved = b::resolve_expr(v, scope);
                apply_walrus(v, scope, false, uncertain_binding);
                resolved
            });
            assign(&node.target, bound, scope);
        }
        Stmt::AugAssign(node) => {
            apply_walrus(&node.value, scope, false, uncertain_binding);
            hide_target(&node.target, scope);
        }
        Stmt::Delete(node) => node.targets.iter().for_each(|t| hide_target(t, scope)),
        _ => {}
    }
}

pub(super) fn collect_module_scope(body: &[Stmt], targets: &Targets<'_>) -> Scope {
    let mut scope = Scope::new();
    apply_stmts(body, &mut scope, targets);
    scope
}

fn apply_stmts(body: &[Stmt], scope: &mut Scope, targets: &Targets<'_>) {
    for stmt in body {
        match stmt {
            Stmt::Import(n) => b::apply_import(n, scope, targets),
            Stmt::ImportFrom(n) => b::apply_import_from(n, scope, targets),
            Stmt::Assign(_) | Stmt::AnnAssign(_) | Stmt::AugAssign(_) | Stmt::Delete(_) => {
                apply_binding(stmt, scope);
            }
            Stmt::TypeAlias(n) => hide_target(&n.name, scope),
            Stmt::FunctionDef(n) => {
                let tb = b::task_decorator_binding(&n.decorator_list, &n.name, scope);
                scope.remove(n.name.as_str());
                if let Some(binding) = tb {
                    scope.insert(n.name.to_string(), binding);
                }
            }
            Stmt::ClassDef(n) => {
                scope.remove(n.name.as_str());
            }
            Stmt::With(n) => {
                for item in &n.items {
                    apply_walrus(&item.context_expr, scope, false, uncertain_binding);
                    if let Some(var) = &item.optional_vars {
                        hide_target(var, scope);
                    }
                }
                apply_stmts(&n.body, scope, targets);
            }
            Stmt::If(_) | Stmt::For(_) | Stmt::While(_) | Stmt::Try(_) | Stmt::Match(_) => {
                let mut assigned = HashSet::new();
                collect_assigned(std::slice::from_ref(stmt), &mut assigned);
                for name in assigned {
                    match scope.get(&name).and_then(uncertain_binding) {
                        Some(u) => {
                            scope.insert(name, u);
                        }
                        None => {
                            scope.remove(&name);
                        }
                    }
                }
            }
            Stmt::Expr(n) => apply_walrus(&n.value, scope, false, uncertain_binding),
            Stmt::Assert(n) => {
                apply_walrus(&n.test, scope, false, uncertain_binding);
                if let Some(msg) = &n.msg {
                    apply_walrus(msg, scope, true, uncertain_binding);
                }
            }
            Stmt::Raise(n) => {
                for expr in [n.exc.as_deref(), n.cause.as_deref()].into_iter().flatten() {
                    apply_walrus(expr, scope, false, uncertain_binding);
                }
            }
            Stmt::Return(n) => {
                if let Some(v) = &n.value {
                    apply_walrus(v, scope, false, uncertain_binding);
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
