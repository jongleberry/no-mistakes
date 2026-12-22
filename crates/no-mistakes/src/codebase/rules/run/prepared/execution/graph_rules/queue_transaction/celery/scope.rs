use super::bindings::{Binding, Scope};
use no_mistakes_dynamodb_engine::python::scope_flow::hide_target;
use ruff_python_ast::Expr;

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
