use super::bindings::{self as b, Scope};
use no_mistakes_dynamodb_engine::python::bindings::hide_target;
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::options::Targets;
use ruff_python_ast::Stmt;

pub(super) fn apply_binding(stmt: &Stmt, scope: &mut Scope) {
    match stmt {
        Stmt::Assign(node) => {
            let bound = b::resolve_expr(&node.value, scope);
            node.targets
                .iter()
                .for_each(|t| b::assign(t, bound.clone(), scope));
        }
        Stmt::AnnAssign(node) => {
            let bound = node.value.as_ref().and_then(|v| b::resolve_expr(v, scope));
            b::assign(&node.target, bound, scope);
        }
        Stmt::AugAssign(node) => hide_target(&node.target, scope),
        Stmt::Delete(node) => node.targets.iter().for_each(|t| hide_target(t, scope)),
        _ => {}
    }
}

pub(super) fn collect_module_scope(body: &[Stmt], targets: &Targets<'_>) -> Scope {
    let mut scope = Scope::new();
    for stmt in body {
        match stmt {
            Stmt::Import(n) => b::apply_import(n, &mut scope, targets),
            Stmt::ImportFrom(n) => b::apply_import_from(n, &mut scope, targets),
            Stmt::Assign(_) | Stmt::AnnAssign(_) | Stmt::AugAssign(_) | Stmt::Delete(_) => {
                apply_binding(stmt, &mut scope);
            }
            Stmt::FunctionDef(n) => {
                let tb = b::task_decorator_binding(&n.decorator_list, &n.name, &scope);
                scope.remove(n.name.as_str());
                if let Some(binding) = tb {
                    scope.insert(n.name.to_string(), binding);
                }
            }
            Stmt::ClassDef(n) => {
                scope.remove(n.name.as_str());
            }
            _ => {}
        }
    }
    scope
}
